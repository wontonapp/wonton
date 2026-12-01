//! 关闭入口与重开：请求途中关闭照样撤销、已升级的连接断开、清空数据关闭并通知、
//! 关闭清掉检查缓存，命令回到 0 也不自动重开。

use super::*;

#[tokio::test]
async fn closing_during_setup_revokes_request_even_after_reopening() {
    for reopen in [false, true] {
        let home = Arc::new(Home::start().await);
        home.register(ENTRY_APP, "entryapp", false, true);
        let hold = home.docker.hold("GET /exec/exec1/json");
        let request_home = home.clone();
        let request = tokio::spawn(async move {
            request_home
                .get(&request_home.host("entryapp"), "/", &entry_public())
                .await
        });
        reached(&hold).await;
        home.manager
            .clients_entry_for_test(&entry_id(), "entryapp", false, false);
        if reopen {
            home.manager
                .clients_entry_for_test(&entry_id(), "entryapp", false, true);
        }
        hold.release();
        let reply = request.await.unwrap();
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "reopen={reopen}");
        assert_eq!(reply.error_kind(), Some("entry_closed"));
        assert!(home.upstream_hits().is_empty());
        if reopen {
            let fresh = home.get(&home.host("entryapp"), "/", &entry_public()).await;
            assert_eq!(fresh.status, StatusCode::OK);
        }
    }
}

#[tokio::test]
async fn closing_then_reopening_revokes_existing_websocket() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", false, true);
    let (listener, addr) = bind().await;
    serve(listener, home.app.clone()).await;
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(format!(
        "GET /ws HTTP/1.1\r\nHost: {}\r\nConnection: Upgrade\r\nUpgrade: echo\r\nx-wonton-entry: public\r\n\r\n",
        home.host("entryapp"),
    ).as_bytes()).await.unwrap();
    let mut head = Vec::new();
    let mut byte = [0; 1];
    while !head.ends_with(b"\r\n\r\n") {
        tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut byte))
            .await
            .unwrap()
            .unwrap();
        head.push(byte[0]);
    }
    assert!(head.starts_with(b"HTTP/1.1 101"));
    stream.write_all(b"ping").await.unwrap();
    let mut echoed = [0; 4];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut echoed))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&echoed, b"ping");
    home.manager
        .clients_entry_for_test(&entry_id(), "entryapp", false, false);
    home.manager
        .clients_entry_for_test(&entry_id(), "entryapp", false, true);
    let mut after_close = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut after_close))
        .await
        .expect("reopening must never restore an old connection")
        .unwrap();
    let fresh = home.get(&home.host("entryapp"), "/", &entry_public()).await;
    assert_eq!(fresh.status, StatusCode::OK);
}
#[tokio::test]
async fn cleared_data_after_setup_closes_and_notifies() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", true, true);
    let host = home.host("entryapp");
    home.docker.on_exec(|_, _, _| (0, String::new()));
    let ok = home.get(&host, "/", &entry_public()).await;
    assert_eq!(ok.status, StatusCode::OK);
    // 注册过管理员（setup_done_ever 落盘）；之后应用数据被清空、容器重启，命令回到 1：
    // 关闭两个入口并通知主人，之后命令回到 0 也不自动重开（C7 的界面才能重开）。
    let record = home.manager.record_for_test(&entry_id()).unwrap();
    assert!(record.setup_done_ever);
    home.docker.set_state(
        &app_container(),
        serde_json::json!({
            "Status": "running", "Running": true,
            "StartedAt": "2026-01-02T00:00:00Z", "Health": {"Status": "healthy"},
        }),
    );
    home.docker.on_exec(|_, _, _| (1, String::new()));
    // 检查得 1 的关闭在这条请求期间生效；守卫撤销优先于检查结果，请求按已关闭如实回答。
    let after = home.get(&host, "/", &entry_public()).await;
    assert_eq!(after.status, StatusCode::FORBIDDEN);
    assert_eq!(after.error_kind(), Some("entry_closed"));
    let closed = home.get(&host, "/", &entry_public()).await;
    assert_eq!(closed.status, StatusCode::FORBIDDEN);
    assert_eq!(closed.error_kind(), Some("entry_closed"));
    let lan = home
        .get(&home.lan_host("entryapp"), "/", &entry_lan())
        .await;
    assert_eq!(lan.status, StatusCode::FORBIDDEN);
    let record = home.manager.record_for_test(&entry_id()).unwrap();
    assert!(!record.clients_entries.public && !record.clients_entries.lan);
    assert!(record.setup_done_ever);
    // 通知从检查任务里异步发出：守卫撤销让请求先返回，等通知落地再断言。
    let notified = async {
        loop {
            let sent = home._fake.state().sent.iter().any(|(_, content)| {
                content["body"]
                    .as_str()
                    .is_some_and(|body| body.contains("io.wonton.test.entry"))
            });
            if sent {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), notified)
        .await
        .expect("the owner must be told about the closed entries");
}

// 关闭入口会清掉该部署代的检查缓存（复审 P2-4）：重开开关后首个请求必须重查，不能命中旧 Done。
#[tokio::test]
async fn closing_entries_forgets_the_setup_cache() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", true, true);
    let host = home.host("entryapp");
    home.docker.on_exec(|_, _, _| (0, String::new()));
    let ok = home.get(&host, "/", &entry_public()).await;
    assert_eq!(ok.status, StatusCode::OK);
    assert!(home.manager.setup_done_cached_for_test(&entry_id()));
    // 数据被清空、容器重启：检查得 1 关闭入口，检查任务里同步清掉检查缓存。
    home.docker.set_state(
        &app_container(),
        serde_json::json!({
            "Status": "running", "Running": true,
            "StartedAt": "2026-01-02T00:00:00Z", "Health": {"Status": "healthy"},
        }),
    );
    home.docker.on_exec(|_, _, _| (1, String::new()));
    let after = home.get(&host, "/", &entry_public()).await;
    assert_eq!(after.status, StatusCode::FORBIDDEN);
    let cleared = async {
        while home.manager.setup_done_cached_for_test(&entry_id()) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), cleared)
        .await
        .expect("closing the entries must forget the setup cache");
}

#[tokio::test]
async fn closed_entries_do_not_reopen_on_zero() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", true, true);
    home.docker.on_exec(|_, _, _| (0, String::new()));
    home.get(&home.host("entryapp"), "/", &entry_public()).await;
    home.docker.set_state(
        &app_container(),
        serde_json::json!({
            "Status": "running", "Running": true,
            "StartedAt": "2026-01-02T00:00:00Z", "Health": {"Status": "healthy"},
        }),
    );
    home.docker.on_exec(|_, _, _| (1, String::new()));
    home.get(&home.host("entryapp"), "/", &entry_public()).await;
    home.docker.set_state(
        &app_container(),
        serde_json::json!({
            "Status": "running", "Running": true,
            "StartedAt": "2026-01-03T00:00:00Z", "Health": {"Status": "healthy"},
        }),
    );
    home.docker.on_exec(|_, _, _| (0, String::new()));
    // 后台重查也不再碰关着的入口：重开是 C7 的开关界面，不是命令说了算。
    home.manager.recheck_clients_setup(None).await;
    assert_eq!(home.docker.execs().len(), 2);
    let reply = home.get(&home.host("entryapp"), "/", &entry_public()).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_kind(), Some("entry_closed"));
}
