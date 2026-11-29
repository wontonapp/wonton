//! 保存当场换掉 endpoint 的中继：删掉的档真的撤掉，endpoint 不可用时报错并留着旧表。

use super::*;
use std::time::Duration;

#[tokio::test]
async fn saving_removes_a_higher_tier_that_the_fallback_had_inserted() {
    use iroh::endpoint::presets;
    use iroh::{RelayMap, RelayMode};

    let settings = RelaySettings::open(startup(
        vec![
            relay("https://first.example.org", 0),
            relay("https://second.example.org", 1),
        ],
        None,
        None,
    ))
    .await
    .unwrap();
    // 这份 map 和 endpoint 共享：插入/撤出都会反映到它上面，用它断言 endpoint 的真实档位。
    let map = RelayMap::empty();
    let endpoint = iroh::Endpoint::builder(presets::Minimal)
        .clear_ip_transports()
        .relay_mode(RelayMode::Custom(map.clone()))
        .bind_addr((std::net::Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .bind()
        .await
        .unwrap();
    // 模拟回退任务已经把第二档插进了 map。
    let fallback = wonton_tunnel::relays::spawn_tier_fallback(
        endpoint.clone(),
        settings.table(),
        Duration::from_secs(30),
        None,
    );
    settings.attach(endpoint.clone(), fallback);
    let second: RelayUrl = "https://second.example.org".parse().unwrap();
    endpoint
        .insert_relay(
            second.clone(),
            Arc::new(relay("https://second.example.org", 1).relay_config()),
        )
        .await;
    // 主人存表时删掉了第二档。
    settings
        .save(RelaySettingsUpdate {
            n0: false,
            entries: vec![RelaySettingUpdate {
                url: "https://first.example.org".into(),
                token: None,
                quic_port: None,
                tier: 0,
            }],
        })
        .await
        .unwrap();
    // 删掉的档必须从 endpoint 的 map 里真的撤掉，旧实现只处理第一档会留下它。
    assert!(
        map.contains(&"https://first.example.org/".parse().unwrap()),
        "第一档应保留"
    );
    assert!(
        !map.contains(&second),
        "删掉的第二档还留在 endpoint 的 map 里"
    );
    endpoint.close().await;
}

#[tokio::test]
async fn a_closed_endpoint_makes_save_return_apply_and_keeps_the_old_table() {
    let settings = RelaySettings::open(startup(
        vec![relay("https://first.example.org", 0)],
        None,
        None,
    ))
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
    endpoint.close().await;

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
    assert!(matches!(error, SaveError::Apply(_)), "{error:?}");
    let urls: Vec<_> = settings
        .snapshot()
        .entries
        .iter()
        .map(|entry| entry.url.clone())
        .collect();
    assert!(
        urls.iter().any(|url| url == "https://first.example.org/"),
        "{urls:?}"
    );
    assert!(
        !urls.iter().any(|url| url.contains("second.example.org")),
        "{urls:?}"
    );
    let mapped: Vec<_> = settings
        .state
        .read()
        .unwrap()
        .mapped
        .iter()
        .map(|url| url.to_string())
        .collect();
    assert_eq!(mapped, ["https://first.example.org/"]);
}
