//! 跳过记在这台设备上，直到渠道换了版本；新版本给服务器设置和设置栏打标记。

use super::*;

#[tokio::test]
async fn a_skipped_version_stays_skipped_until_the_channel_moves_on() {
    let mut rig = Rig::new().await;
    reports(&rig, &idle(offer(NEW)));
    rig.connected().await;
    rig.wait_for(|view| view.core_upgrade.offer.is_some()).await;

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SkipCoreUpgrade {
                digest: NEW.to_owned(),
            },
        })
        .unwrap();
    assert!(rig.app.plugins().core_upgrade.offer_skipped);

    rig.reopen();
    let view = rig
        .wait_for(|view| view.core_upgrade.offer.is_some())
        .await
        .core_upgrade;
    assert!(view.offer_skipped, "跳过记在这台设备上");

    reports(&rig, &idle(offer("sha256:newer")));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshCoreUpgrade { manual: true },
        })
        .unwrap();
    let view = rig
        .wait_for(|view| {
            view.core_upgrade
                .offer
                .as_ref()
                .is_some_and(|offer| offer.digest == "sha256:newer")
        })
        .await
        .core_upgrade;
    assert!(!view.offer_skipped);
}

#[tokio::test]
async fn a_new_version_marks_the_server_setting_and_the_settings_tab_until_skipped() {
    let rig = Rig::new().await;
    reports(&rig, &idle(offer(NEW)));
    rig.connected().await;
    rig.wait_for(|view| view.core_upgrade.offer.is_some()).await;
    let marked = |rig: &Rig| {
        let server = rig
            .app
            .settings()
            .sections
            .iter()
            .flat_map(|s| s.entries.clone())
            .find_map(|entry| match entry {
                SettingsEntry::Server {
                    status, upgrade, ..
                } => Some((status, upgrade)),
                _ => None,
            });
        // 设置的红点现在在侧边栏上（栏上默认没有设置这一项）。
        let badge = rig.app.plugins().sidebar.settings_badge;
        (server, Some(badge))
    };
    let deadline = tokio::time::Instant::now() + WAIT;
    while marked(&rig) != (Some((HomeStatus::Connected, true)), Some(true)) {
        assert!(tokio::time::Instant::now() < deadline, "{:?}", marked(&rig));
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SkipCoreUpgrade {
                digest: NEW.to_owned(),
            },
        })
        .unwrap();
    while marked(&rig) != (Some((HomeStatus::Connected, false)), Some(false)) {
        assert!(tokio::time::Instant::now() < deadline, "{:?}", marked(&rig));
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}
