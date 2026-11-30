//! 会失效的插件按 App 的语言写成一行行原因，壳只渲染。

use super::*;

/// 服务端报了会新失效的插件：客户端核心按 App 的语言把每个原因写一行，壳只渲染。
#[tokio::test]
async fn the_breaking_plugins_details_are_written_in_the_apps_language() {
    let rig = Rig::new().await;
    let mut check = idle(offer(NEW));
    let CoreUpgradeCheck::Ready { offer } = &mut check.check else {
        panic!("{check:?}");
    };
    offer.compat = CoreUpgradeCompat::Breaking {
        plugins: vec![CoreUpgradeBreakingPlugin {
            id: "app.immich.photos".into(),
            reasons: vec![
                CoreUpgradeBreakingReason {
                    category: CoreUpgradeCompatCategory::SpecUnsupported,
                    raw: "0.13".into(),
                },
                CoreUpgradeBreakingReason {
                    category: CoreUpgradeCompatCategory::Other,
                    raw: String::new(),
                },
            ],
        }],
    };
    reports(&rig, &check);
    rig.connected().await;
    let view = rig
        .wait_for(|view| !view.core_upgrade.compat_details.is_empty())
        .await;
    let details = &view.core_upgrade.compat_details;
    assert_eq!(details.len(), 1, "{details:?}");
    assert_eq!(details[0].id, "app.immich.photos");
    assert_eq!(details[0].lines.len(), 2, "{details:?}");
    assert!(
        details[0].lines[0].contains("0.13"),
        "{:?}",
        details[0].lines
    );
}
