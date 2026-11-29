//! 插件状态与页面被拿掉时映射到页面状态和红点。

use super::*;

#[tokio::test]
async fn plugin_states_and_page_removal_map_to_tabs() {
    let (rig, page_tab, plugin) = connected_page_rig("app.states", "state").await;
    let plugin_id = "app.states";
    let page_id = "state";
    let states = [
        (
            PluginState::Running {
                health: PluginHealth::Unknown,
            },
            TabState::Ready,
        ),
        (PluginState::Installing, TabState::Starting),
        (PluginState::Upgrading, TabState::Upgrading),
        (
            PluginState::Degraded {
                reason: "健康检查失败".to_owned(),
            },
            TabState::Failed {
                reason: "健康检查失败".to_owned(),
            },
        ),
        (PluginState::Uninstalling, TabState::Uninstalling),
        (PluginState::Unknown, TabState::Unknown),
    ];
    for (status, expected) in states {
        rig.core.set_lists(vec![vec![web_plugin(
            plugin_id,
            status,
            vec![page(page_id)],
        )]]);
        rig.app
            .dispatch(Action::Plugins {
                action: wonton_protocol::PluginAction::RefreshPlugins,
            })
            .unwrap();
        let view = wait_pages(&rig, |view| item(view, &page_tab).state == expected).await;
        let tab_page = item(&view, &page_tab);
        assert_eq!(tab_page.state, expected);
        // 侧边栏行的红点跟着插件状态走：不在运行就不亮“出问题”以外的升级点。
        let badge = rig
            .app
            .plugins()
            .sidebar
            .apps
            .first()
            .map(|app| app.badge.problem)
            .unwrap_or(false);
        assert_eq!(badge, matches!(expected, TabState::Failed { .. }));
    }

    // 页面被新版本拿掉：状态页如实说，红点亮。
    rig.core.set_lists(vec![vec![web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        Vec::new(),
    )]]);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshPlugins,
        })
        .unwrap();
    wait_pages(&rig, |view| {
        item(view, &page_tab).state == TabState::PageRemoved
    })
    .await;
    assert!(
        rig.app
            .plugins()
            .sidebar
            .apps
            .first()
            .is_some_and(|app| app.badge.problem)
    );

    rig.core.set_lists(vec![vec![plugin]]);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshPlugins,
        })
        .unwrap();
    wait_pages(&rig, |view| item(view, &page_tab).state == TabState::Ready).await;
}
