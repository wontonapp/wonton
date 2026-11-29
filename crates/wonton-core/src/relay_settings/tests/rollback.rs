//! 写文件失败：报 Store，并把 endpoint 换回旧表。

use super::*;

#[tokio::test]
async fn a_file_write_failure_returns_store_and_rolls_the_endpoint_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("relays.json");
    let settings = RelaySettings::open(startup(vec![], None, Some(&path)))
        .await
        .unwrap();
    let endpoint = empty_test_endpoint().await;
    let fallback = wonton_tunnel::relays::spawn_tier_fallback(
        endpoint.clone(),
        settings.table(),
        wonton_tunnel::relays::FALLBACK_AFTER,
        None,
    );
    settings.attach(endpoint.clone(), fallback);
    let before: Vec<_> = settings
        .state
        .read()
        .unwrap()
        .mapped
        .iter()
        .map(|url| url.to_string())
        .collect();
    // 让写文件那一步失败：把目标路径换成目录，临时文件 persist 不过去。
    std::fs::create_dir(&path).unwrap();

    let error = settings
        .save(RelaySettingsUpdate {
            n0: false,
            entries: vec![RelaySettingUpdate {
                url: "https://second.example.org".into(),
                token: None,
                quic_port: None,
                tier: 0,
            }],
        })
        .await
        .unwrap_err();
    assert!(matches!(error, SaveError::Store(_)), "{error:?}");
    let after: Vec<_> = settings
        .state
        .read()
        .unwrap()
        .mapped
        .iter()
        .map(|url| url.to_string())
        .collect();
    assert_eq!(after, before, "写文件失败后 endpoint 应换回旧表");
    assert!(
        !settings
            .snapshot()
            .entries
            .iter()
            .any(|entry| entry.url.contains("second.example.org")),
        "快照里不应出现没存下的新表"
    );
    endpoint.close().await;
}
