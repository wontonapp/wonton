//! 凭据命令结局未知：没回来前只看不动；命令没启动就补发，exec 记录丢了就重新验证。

use super::*;

/// 凭据命令的结局未知（#643 的超时）：容器照常运行、原因写明；命令在引擎侧完成后，
/// 巡检自己对账恢复，不重启、不重建、不换钥匙、不补发写命令。
#[tokio::test]
pub(crate) async fn an_unknown_command_outcome_recovers_once_the_command_settles() {
    let bed = bed().await;
    bed.manager
        .install(&consumer(), &models(), super::langs())
        .await
        .unwrap();
    let web = container_name("app-test", "web");
    let env_before = web_env(&bed);
    let creations = bed.docker.creations(&web);

    // 网关丢了状态；重签的命令已创建，但启动时连接断了：结局未知，对账失败。
    bed.keys.lock().unwrap().remove("app.test");
    bed.docker.fail_next_exec_start("connection reset", true);
    let failures = bed.manager.reconcile_models().await;
    assert_eq!(failures.len(), 1);
    let consumer = bed
        .manager
        .list()
        .into_iter()
        .find(|p| p.id.as_str() == "app.test")
        .unwrap();
    assert!(
        matches!(consumer.status, PluginStatus::Running),
        "{:?}",
        consumer.status
    );
    let hints = bed.hints().await.hints;
    let [hint] = hints.as_slice() else {
        panic!("命令结局未知时应有轻提示: {hints:?}");
    };
    assert_eq!(
        hint.category,
        wonton_protocol::PluginHintCategory::ModelsNotConnected
    );
    assert!(
        hint.detail
            .as_deref()
            .is_some_and(|d| d.contains("connection reset")),
        "{hint:?}"
    );

    // 巡检只看不动：命令没回来之前不签发、不吊销、不清原因。
    bed.manager.watch_containers().await;
    let consumer = bed
        .manager
        .list()
        .into_iter()
        .find(|p| p.id.as_str() == "app.test")
        .unwrap();
    assert!(matches!(consumer.status, PluginStatus::Running));
    assert!(
        bed.hints()
            .await
            .hints
            .iter()
            .any(|h| h.category == wonton_protocol::PluginHintCategory::ModelsNotConnected)
    );
    let execs = credential_execs(&bed, "app.test");

    // 命令在网关那边其实完成了（钥匙登记回去了）：下一次巡检自己恢复。
    let key = env_before["KEY"].clone();
    bed.keys.lock().unwrap().insert("app.test".into(), key);
    bed.docker.finish_last_exec(0);
    bed.manager.watch_containers().await;
    let consumer = bed
        .manager
        .list()
        .into_iter()
        .find(|p| p.id.as_str() == "app.test")
        .unwrap();
    assert!(matches!(consumer.status, PluginStatus::Running));
    assert!(
        !bed.hints()
            .await
            .hints
            .iter()
            .any(|h| h.category == wonton_protocol::PluginHintCategory::ModelsNotConnected)
    );
    assert_eq!(bed.docker.creations(&web), creations, "恢复不重建容器");
    assert_eq!(web_env(&bed), env_before, "恢复不换凭据");
    assert_eq!(
        credential_execs(&bed, "app.test"),
        execs,
        "恢复不补发写命令"
    );
}

/// 命令创建了但根本没启动（Docker 报没在跑、也没有退出码）：结局其实已经定了。
/// 巡检按原值补发一次，网关收下就恢复，不重建容器。
#[tokio::test]
pub(crate) async fn an_unknown_command_that_never_started_settles_and_retries() {
    let bed = bed().await;
    bed.manager
        .install(&consumer(), &models(), super::langs())
        .await
        .unwrap();
    let web = container_name("app-test", "web");
    let env_before = web_env(&bed);
    let creations = bed.docker.creations(&web);

    bed.keys.lock().unwrap().remove("app.test");
    bed.docker.fail_next_exec_start("connection reset", false);
    assert_eq!(bed.manager.reconcile_models().await.len(), 1);
    assert!(
        bed.hints()
            .await
            .hints
            .iter()
            .any(|h| h.category == wonton_protocol::PluginHintCategory::ModelsNotConnected)
    );

    // 命令没跑，网关还缺这把钥匙：巡检补发成功，提示清掉。
    bed.manager.watch_containers().await;
    assert!(
        !bed.hints()
            .await
            .hints
            .iter()
            .any(|h| h.category == wonton_protocol::PluginHintCategory::ModelsNotConnected)
    );
    assert_eq!(bed.docker.creations(&web), creations, "恢复不重建容器");
    assert_eq!(web_env(&bed), env_before, "恢复不换凭据");
}

/// 凭据命令进行中网关容器重启：Docker 把 exec 记录丢掉了，不能一直卡在“结局未知”。
/// 命令也许已经在重启前落地，重新验证同一份凭据就能确定。
#[tokio::test]
pub(crate) async fn an_unknown_command_whose_exec_vanished_recovers_by_verifying() {
    let bed = bed().await;
    bed.manager
        .install(&consumer(), &models(), super::langs())
        .await
        .unwrap();
    let web = container_name("app-test", "web");
    let env_before = web_env(&bed);
    let creations = bed.docker.creations(&web);

    bed.keys.lock().unwrap().remove("app.test");
    bed.docker.fail_next_exec_start("connection reset", true);
    assert_eq!(bed.manager.reconcile_models().await.len(), 1);

    // 命令在引擎侧跑完并登记了钥匙，核心没等到结果；紧接着网关容器重启，exec 查不到了。
    let key = env_before["KEY"].clone();
    bed.keys.lock().unwrap().insert("app.test".into(), key);
    bed.docker.forget_execs();
    let execs = credential_execs(&bed, "app.test");
    bed.manager.watch_containers().await;

    assert!(
        !bed.hints()
            .await
            .hints
            .iter()
            .any(|h| h.category == wonton_protocol::PluginHintCategory::ModelsNotConnected)
    );
    assert_eq!(
        credential_execs(&bed, "app.test"),
        execs,
        "凭据已生效，不补发命令"
    );
    assert_eq!(bed.docker.creations(&web), creations, "恢复不重建容器");
    assert_eq!(web_env(&bed), env_before, "恢复不换凭据");
}
