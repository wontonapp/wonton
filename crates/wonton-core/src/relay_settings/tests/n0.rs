//! n0 兜底：删掉的项不复活，没有主人配置时表就是整组 n0，关掉再打开整组回来。

use super::*;

#[tokio::test]
async fn deleting_one_n0_entry_stays_deleted_while_the_fallback_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("relays.json");
    let settings = RelaySettings::open(startup(vec![], None, Some(&path)))
        .await
        .unwrap();
    let n0: Vec<RelayUrl> = wonton_tunnel::relays::n0_relays(0)
        .map(|relay| relay.url)
        .collect();
    assert!(n0.len() >= 2, "n0 组至少两台：{n0:?}");
    let kept = n0[0].clone();
    settings
        .save(RelaySettingsUpdate {
            n0: true,
            entries: vec![RelaySettingUpdate {
                url: kept.to_string(),
                token: None,
                quic_port: None,
                tier: 0,
            }],
        })
        .await
        .unwrap();
    let reopened = RelaySettings::open(startup(vec![], None, Some(&path)))
        .await
        .unwrap();
    let urls: Vec<String> = reopened
        .snapshot()
        .entries
        .iter()
        .map(|entry| entry.url.clone())
        .collect();
    assert!(urls.iter().any(|url| url == kept.as_str()), "{urls:?}");
    for removed in n0.iter().skip(1) {
        assert!(
            !urls.iter().any(|url| url == removed.as_str()),
            "{} 复活了：{urls:?}",
            removed
        );
    }
}

#[tokio::test]
async fn with_no_owner_config_the_table_is_exactly_the_n0_group() {
    let settings = RelaySettings::open(startup(vec![], None, None))
        .await
        .unwrap();
    let snapshot = settings
        .save(RelaySettingsUpdate {
            n0: true,
            entries: vec![],
        })
        .await
        .unwrap();
    let expected: Vec<String> = n0_relays(0).map(|relay| relay.url.to_string()).collect();
    let urls: Vec<_> = snapshot
        .entries
        .iter()
        .map(|entry| entry.url.clone())
        .collect();
    assert_eq!(urls, expected);
    assert!(
        snapshot
            .entries
            .iter()
            .all(|entry| entry.source == RelaySource::Builtin)
    );
}

#[tokio::test]
async fn turning_n0_off_and_back_on_restores_the_whole_group() {
    // 两种情况都要：n0 只靠兜底加进来（公开构建），和 n0 被预置写进了内置表。
    for n0_in_builtin in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("relays.json");
        let builtin: Vec<Relay> = if n0_in_builtin {
            n0_relays(0).collect()
        } else {
            Vec::new()
        };
        let settings = RelaySettings::open(startup(builtin.clone(), None, Some(&path)))
            .await
            .unwrap();
        settings
            .save(RelaySettingsUpdate {
                n0: false,
                entries: vec![],
            })
            .await
            .unwrap();
        settings
            .save(RelaySettingsUpdate {
                n0: true,
                entries: vec![],
            })
            .await
            .unwrap();
        let urls: Vec<_> = RelaySettings::open(startup(builtin, None, Some(&path)))
            .await
            .unwrap()
            .snapshot()
            .entries
            .into_iter()
            .map(|entry| entry.url)
            .collect();
        let expected: Vec<String> = n0_relays(0).map(|relay| relay.url.to_string()).collect();
        assert_eq!(urls, expected, "n0_in_builtin={n0_in_builtin}");
    }
}
