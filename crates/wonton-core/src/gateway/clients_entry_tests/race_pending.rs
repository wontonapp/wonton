//! 检查未完成时：重启要重查、首次未注册保持入口开、状态不确定回 503 并后台重试、
//! 并发请求共享一次检查、旧部署的检查结果不能放行新部署。

use super::*;

#[tokio::test]
async fn restarted_container_must_pass_setup_again_before_forwarding() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", false, true);
    let host = home.host("entryapp");
    let first = home.get(&host, "/", &entry_public()).await;
    assert_eq!(first.status, StatusCode::OK);
    // 容器重启换了启动代：查不出（7）时状态不确定，暂停转发回 503；查到 1 且注册过管理员的
    // 场景由 `cleared_data_after_setup_closes_and_notifies` 覆盖（关闭）。
    home.docker.on_exec(|_, _, _| (7, String::new()));
    home.docker.set_state(
        &app_container(),
        serde_json::json!({
            "Status": "running", "Running": true,
            "StartedAt": "2026-01-02T00:00:00Z", "Health": {"Status": "healthy"},
        }),
    );
    let restarted = home.get(&host, "/", &entry_public()).await;
    assert_eq!(restarted.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(restarted.error_kind(), Some("plugin_unavailable"));
    assert_eq!(home.upstream_hits().len(), 1);
}

#[tokio::test]
async fn first_pending_keeps_entries_open() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", true, true);
    let host = home.host("entryapp");
    home.docker.on_exec(|_, _, _| (1, String::new()));
    let pending = home.get(&host, "/", &entry_public()).await;
    // 从没注册过管理员的得 1 只是主人还没注册：409，入口保持开，让主人去注册（ADR-0022）。
    assert_eq!(pending.status, StatusCode::CONFLICT);
    assert_eq!(pending.error_kind(), Some("setup_pending"));
    let record = home.manager.record_for_test(&entry_id()).unwrap();
    assert!(record.clients_entries.public);
    assert!(!record.setup_done_ever);
    let again = home.get(&host, "/", &entry_public()).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    let lan = home
        .get(&home.lan_host("entryapp"), "/", &entry_lan())
        .await;
    assert_eq!(lan.status, StatusCode::CONFLICT);
    assert!(home._fake.state().sent.is_empty());
}
#[tokio::test]
async fn undetermined_state_is_retried_by_the_background_watch() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", false, true);
    home.docker
        .on_exec(|_, _, _| (7, "still starting".to_owned()));
    let first = home.get(&home.host("entryapp"), "/", &entry_public()).await;
    assert_eq!(first.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(home.docker.execs().len(), 1);
    // 后台重查（请求之外）也查未知状态：还查不出时再执行一次。
    home.manager.recheck_clients_setup(None).await;
    assert_eq!(home.docker.execs().len(), 2);
    // 主人注册完管理员，后台重查把状态翻过来，下一个请求放行。
    home.docker.on_exec(|_, _, _| (0, String::new()));
    home.manager.recheck_clients_setup(None).await;
    let ok = home.get(&home.host("entryapp"), "/", &entry_public()).await;
    assert_eq!(ok.status, StatusCode::OK);
}

#[tokio::test]
async fn concurrent_requests_share_one_setup_check() {
    let home = Arc::new(Home::start().await);
    home.register(ENTRY_APP, "entryapp", false, true);
    // exec 的结果在 start 时按当时的 handler 定死：先设成返回 1，检查应回 Pending。
    home.docker.on_exec(|_, _, _| (1, String::new()));
    let hold = home.docker.hold("GET /exec/exec1/json");
    let requests: Vec<_> = (0..3)
        .map(|_| {
            let home = home.clone();
            tokio::spawn(
                async move { home.get(&home.host("entryapp"), "/", &entry_public()).await },
            )
        })
        .collect();
    reached(&hold).await;
    // 并发请求共享同一次检查：只创建一条命令，不放大成多条 Docker exec。
    assert_eq!(home.docker.execs().len(), 1);
    hold.release();
    for request in requests {
        let reply = request.await.unwrap();
        assert_eq!(reply.status, StatusCode::CONFLICT);
        assert_eq!(reply.error_kind(), Some("setup_pending"));
    }
    assert_eq!(home.docker.execs().len(), 1);
    assert!(home.upstream_hits().is_empty());
}

#[tokio::test]
async fn previous_deployment_check_cannot_authorize_replacement() {
    let home = Arc::new(Home::start().await);
    home.register(ENTRY_APP, "entryapp", false, true);
    let hold = home.docker.hold("GET /exec/exec1/json");
    let request_home = home.clone();
    let old_request = tokio::spawn(async move {
        request_home
            .get(&request_home.host("entryapp"), "/", &entry_public())
            .await
    });
    reached(&hold).await;
    home.register(ENTRY_APP, "entryapp", false, true);
    home.docker.on_exec(|_, _, _| (1, String::new()));
    hold.release();
    let old = old_request.await.unwrap();
    assert_ne!(old.status, StatusCode::OK);
    assert!(home.upstream_hits().is_empty());
    let current = home.get(&home.host("entryapp"), "/", &entry_public()).await;
    assert_eq!(current.status, StatusCode::CONFLICT);
    assert_eq!(current.error_kind(), Some("setup_pending"));
    assert!(home.upstream_hits().is_empty());
}
