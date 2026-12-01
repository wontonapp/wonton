//! 对账失败：容器照常运行，原因进轻提示；巡检反复失败不假装恢复，网关缓过来自己重试。

use super::*;

/// 对账失败：容器状态不动（不撒谎说“异常”），原因写进详情页的轻提示；巡检按原值补发，
/// 网关还拒绝就一直带着原因，容器和凭据都不换。
#[tokio::test]
pub(crate) async fn a_failed_reconcile_keeps_the_container_running_and_carries_the_reason() {
    let bed = bed().await;
    bed.manager
        .install(&consumer(), &models(), super::langs())
        .await
        .unwrap();
    // 网关重启后不认旧凭据，重签又被拒绝。
    bed.keys.lock().unwrap().remove("app.test");
    bed.docker.on_exec(|_, _, _| (1, "网关坏了".to_owned()));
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
        panic!("对账失败的使用方应有轻提示: {hints:?}");
    };
    assert_eq!(
        hint.category,
        wonton_protocol::PluginHintCategory::ModelsNotConnected
    );
    assert!(
        hint.detail
            .as_deref()
            .is_some_and(|d| d.contains("网关坏了")),
        "{hint:?}"
    );

    let web = container_name("app-test", "web");
    let execs = credential_execs(&bed, "app.test");
    let creations = bed.docker.creations(&web);
    let env_before = web_env(&bed);
    bed.manager.watch_containers().await;
    bed.manager.watch_containers().await;
    let consumer = bed
        .manager
        .list()
        .into_iter()
        .find(|p| p.id.as_str() == "app.test")
        .unwrap();
    assert!(matches!(consumer.status, PluginStatus::Running));
    let hints = bed.hints().await.hints;
    let [hint] = hints.as_slice() else {
        panic!("网关不认凭据时轻提示不能消失: {hints:?}");
    };
    assert_eq!(
        hint.category,
        wonton_protocol::PluginHintCategory::ModelsNotConnected
    );
    assert!(
        hint.detail
            .as_deref()
            .is_some_and(|d| d.contains("网关坏了")),
        "{hint:?}"
    );
    assert!(
        credential_execs(&bed, "app.test") > execs,
        "巡检要拿原值补发凭据命令"
    );
    assert_eq!(bed.docker.creations(&web), creations, "巡检不重建容器");
    assert_eq!(web_env(&bed), env_before, "巡检不换凭据");
}

#[tokio::test]
pub(crate) async fn the_watch_retries_a_failed_reconcile_and_the_consumer_recovers() {
    let bed = bed().await;
    bed.manager
        .install(&consumer(), &models(), super::langs())
        .await
        .unwrap();
    let web = container_name("app-test", "web");
    let key = web_env(&bed)["KEY"].clone();
    let status = |bed: &Bed| {
        bed.manager
            .list()
            .into_iter()
            .find(|p| p.id.as_str() == "app.test")
            .unwrap()
            .status
    };

    // 网关丢了状态，重签时又一时应答慢（I/O 压力下命令超时）：对账失败，容器状态照实报，原因进轻提示。
    bed.keys.lock().unwrap().remove("app.test");
    bed.docker.on_exec(|_, _, _| (1, "命令超时".to_owned()));
    assert_eq!(bed.manager.reconcile_models().await.len(), 1);
    assert!(
        matches!(status(&bed), PluginStatus::Running),
        "{:?}",
        status(&bed)
    );
    let reason = bed
        .hints()
        .await
        .hints
        .into_iter()
        .find(|h| h.category == wonton_protocol::PluginHintCategory::ModelsNotConnected)
        .and_then(|h| h.detail)
        .expect("对账失败的使用方应有轻提示");
    assert!(reason.contains("命令超时"), "{reason}");

    // 还没好：下一轮巡检重试还是失败，继续带着原因，不假装恢复，也不重建容器。
    bed.manager.watch_containers().await;
    assert!(matches!(status(&bed), PluginStatus::Running));
    let reason = bed
        .hints()
        .await
        .hints
        .into_iter()
        .find(|h| h.category == wonton_protocol::PluginHintCategory::ModelsNotConnected)
        .and_then(|h| h.detail)
        .expect("网关不认凭据时轻提示不能消失");
    assert!(reason.contains("命令超时"), "{reason}");
    assert_eq!(bed.docker.creations(&web), 1);

    // 网关缓过来了：下一轮巡检自己重试凭据，容器没白重建，状态回到运行中。
    bed.docker.on_exec(credential_script(bed.keys.clone()));
    bed.manager.watch_containers().await;
    assert!(
        matches!(status(&bed), PluginStatus::Running),
        "{:?}",
        status(&bed)
    );
    assert_eq!(web_env(&bed)["KEY"], key, "重试沿用记下的同一个值");
    assert_eq!(bed.docker.creations(&web), 1);
}
