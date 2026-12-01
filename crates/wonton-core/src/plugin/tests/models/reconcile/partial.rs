//! 一个凭据失败不影响其余：一轮里逐个试，只重签失败的那个，成功的值原样留着。

use super::*;

#[tokio::test]
pub(crate) async fn a_failed_retry_still_tries_the_rest_and_replaces_only_the_failed_value() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_test_writer()
        .try_init();
    let bed = bed().await;
    let source = package(
        "  gateway:\n    image: hermes\n    environment:\n      KEY: ${WONTON_MODEL_API_KEY}\n  \
         web:\n    image: nginx\n    environment:\n      KEY: ${WONTON_MODEL_API_KEY}",
        "  bot: {display_name: {zh: 测试, en: Test}}\n  bots: {services: [gateway]}\n  \
         permissions: [matrix.bot, models]",
    );
    let granted = vec!["matrix.bot".parse().unwrap(), "models".parse().unwrap()];
    bed.manager
        .install(&source, &granted, super::langs())
        .await
        .unwrap();
    let first = "app.test".to_owned();
    let second = "app.test/default".to_owned();
    let before = stored_keys(&bed);
    let status = |bed: &Bed| {
        bed.manager
            .list()
            .into_iter()
            .find(|p| p.id.as_str() == "app.test")
            .unwrap()
            .status
    };

    // 网关丢了状态，第一个凭据一直超时，第二个每次都正常：一轮里两个都要试，不能撞到第一个就收手。
    bed.keys.lock().unwrap().clear();
    let keys = bed.keys.clone();
    let issues = Arc::new(Mutex::new(BTreeMap::<String, usize>::new()));
    let counted = issues.clone();
    let failing = first.clone();
    bed.docker.on_exec(move |_, cmd, stdin| {
        let value = String::from_utf8_lossy(stdin).trim().to_owned();
        let mut keys = keys.lock().unwrap();
        let mut issues = counted.lock().unwrap();
        match cmd {
            [_, _, action, name] if action == "issue" => {
                let count = issues.entry(name.clone()).or_default();
                *count += 1;
                if name == &failing && *count <= 2 {
                    (1, "命令超时".to_owned())
                } else {
                    // 网关的 issue 收下 stdin 的值：重新签发成功时值不变，同一个值又认了。
                    keys.entry(name.clone()).or_insert(value);
                    (0, String::new())
                }
            }
            [_, _, action, name] if action == "revoke" => {
                keys.remove(name);
                (0, String::new())
            }
            _ => (2, "用法不对".to_owned()),
        }
    });

    // 对账失败：两个凭据都试过，第二个照常重新签发了同一个值。
    assert_eq!(bed.manager.reconcile_models().await.len(), 1);
    assert_eq!(issues.lock().unwrap()[&second], 1);
    assert_eq!(stored_keys(&bed)[&second], before[&second]);
    // 再一轮还是失败：轻提示里带上是哪个凭据，第二个也又试了一次。
    bed.manager.watch_containers().await;
    let reason = bed
        .hints()
        .await
        .hints
        .into_iter()
        .find(|h| h.category == wonton_protocol::PluginHintCategory::ModelsNotConnected)
        .and_then(|h| h.detail)
        .expect("凭据还在失败，使用方应继续带着轻提示");
    assert!(reason.contains(&format!("{first}: ")), "{reason}");
    assert_eq!(issues.lock().unwrap()[&second], 2);
    // 第三轮缓过来：坏的那个重新签发、第二个也照试一遍，状态回去。
    bed.manager.watch_containers().await;
    let counts = issues.lock().unwrap().clone();
    assert_eq!(counts[&first], 3, "{counts:?}");
    assert!(
        matches!(status(&bed), PluginStatus::Running),
        "{:?}",
        status(&bed)
    );
    let after = stored_keys(&bed);
    assert_eq!(after, before, "值没变：重签发只重建网关里的那条记录");
    let gateway = env_of_container(
        &bed.docker,
        &Instance::default().bot_container("app-test", "gateway", "default"),
    );
    assert_eq!(gateway["KEY"], before[&second], "好的那个凭据原样留着");
}
