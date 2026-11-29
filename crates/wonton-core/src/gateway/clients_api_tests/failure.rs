//! 重载或写配置失败要回滚，不能报成功。

use super::*;

#[tokio::test]
async fn reload_failure_rolls_back_switch() {
    let rig = Rig::start_with_reload(
        true,
        true,
        true,
        "Success=1\n",
        false,
        Some(("Success=0\n--\nsignal rejected\n", 1, usize::MAX)),
    )
    .await;
    assert_eq!(rig.switch("public", true).await.status, StatusCode::OK);
    let before = rig.crt_list("public");
    let guard = rig
        .gateway
        .clients
        .resolve("client", crate::clients::state::Kind::Public)
        .unwrap()
        .unwrap()
        .revoked;

    let reply = rig.switch("public", false).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.error_kind(), Some("ingress_unavailable"));
    assert!(
        rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .public
    );
    assert_eq!(rig.crt_list("public"), before);
    assert!(*guard.borrow(), "回滚不能复活已经关闭的连接");
}

#[tokio::test]
async fn write_failure_keeps_switch_closed() {
    let rig = Rig::start(true, true, true).await;
    let before = std::fs::read(rig.install.join("entry/haproxy.cfg")).unwrap();
    // 原子写入要创建这个临时文件；目录占位让写入失败，但旧配置仍可读。
    std::fs::create_dir(rig.install.join("entry/certs/public.tmp")).unwrap();
    let reply = rig.switch("public", true).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.error_kind(), Some("ingress_unavailable"));
    assert!(
        !rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .public
    );
    assert_eq!(
        std::fs::read(rig.install.join("entry/haproxy.cfg")).unwrap(),
        before
    );
    assert!(!rig.crt_list("public").contains("client.home.example.test"));
}

#[tokio::test(start_paused = true)]
async fn a_reload_still_in_progress_is_retried() {
    // 装机首次启动就对账时，入口的主进程可能刚起来、上一次重载还没完。
    let rig = Rig::start_with_reload(
        true,
        true,
        true,
        "Success=1\n",
        false,
        Some(("Success=0\n--\nAnother reload is still in progress\n", 0, 1)),
    )
    .await;
    assert_eq!(rig.switch("public", true).await.status, StatusCode::OK);
    assert!(rig.reloads() >= 2, "第一次回过重载中，要再试");
}

#[tokio::test]
async fn rejected_configuration_never_opens_entry() {
    let rig = Rig::start_with_reload(
        true,
        true,
        true,
        "Success=0\n--\ninvalid certificate\n",
        false,
        Some(("Success=0\n--\ninvalid certificate\n", 0, usize::MAX)),
    )
    .await;
    let reply = rig.switch("public", true).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.error_kind(), Some("ingress_unavailable"));
    assert!(
        !rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .public
    );
    assert!(!rig.crt_list("public").contains("client.home.example.test"));
    assert_eq!(rig.reloads(), 2, "首发和回滚各问过一次入口");
}
