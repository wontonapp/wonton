//! 页面的加载失败与恢复：失败原因按状态判断，重载计数只属于重载。

use super::*;

#[tokio::test]
async fn tab_load_failures_have_specific_causes_and_reload() {
    let (rig, page_tab, plugin) = connected_page_rig("app.failures", "failure").await;
    let plugin_id = "app.failures";
    let page_id = "failure";
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::TabLoadFailed {
                page: PlacedTab::Page {
                    tab: page_tab.clone(),
                },
                status: None,
            },
        })
        .unwrap();
    let transport = rig.app.pages();
    assert!(matches!(
        item(&transport, &page_tab).state,
        TabState::LoadFailed {
            failure: TabLoadFailure::Transport,
            status: None,
            details: Some(_)
        }
    ));
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::TabLoadFailed {
                page: PlacedTab::Page {
                    tab: page_tab.clone(),
                },
                status: Some(502),
            },
        })
        .unwrap();
    let upstream = rig.app.pages();
    assert!(matches!(
        item(&upstream, &page_tab).state,
        TabState::LoadFailed {
            failure: TabLoadFailure::Upstream,
            status: Some(502),
            details: Some(_)
        }
    ));

    rig.core.set_lists(vec![vec![web_plugin(
        plugin_id,
        PluginState::Installing,
        vec![page(page_id)],
    )]]);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshPlugins,
        })
        .unwrap();
    wait_plugin_status(&rig, plugin_id, PluginState::Installing).await;
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::TabLoadFailed {
                page: PlacedTab::Page {
                    tab: page_tab.clone(),
                },
                status: Some(503),
            },
        })
        .unwrap();
    assert!(matches!(
        item(&rig.app.pages(), &page_tab).state,
        TabState::LoadFailed {
            failure: TabLoadFailure::PluginNotReady,
            status: Some(503),
            details: Some(_)
        }
    ));

    rig.core.set_lists(vec![vec![plugin]]);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshPlugins,
        })
        .unwrap();
    wait_pages(&rig, |view| item(view, &page_tab).state == TabState::Ready).await;
    let before = item(&rig.app.pages(), &page_tab).reload;
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::ReloadTab {
                page: PlacedTab::Page {
                    tab: page_tab.clone(),
                },
            },
        })
        .unwrap();
    let restarted_view = rig.app.pages();
    let reloaded = item(&restarted_view, &page_tab);
    assert_eq!(reloaded.state, TabState::Ready);
    assert_eq!(reloaded.reload, before + 1);
}

#[tokio::test]
async fn tab_load_succeeded_clears_failure_without_counting_a_reload() {
    let (rig, page_tab, _) = connected_page_rig("app.recovery", "recovery").await;
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::TabLoadFailed {
                page: PlacedTab::Page {
                    tab: page_tab.clone(),
                },
                status: Some(502),
            },
        })
        .unwrap();
    assert!(matches!(
        item(&rig.app.pages(), &page_tab).state,
        TabState::LoadFailed {
            failure: TabLoadFailure::Upstream,
            status: Some(502),
            details: Some(_)
        }
    ));

    // 按返回回到成功的历史页：壳报告加载成功，失败状态清掉，reload 计数不动。
    let before = item(&rig.app.pages(), &page_tab).reload;
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::TabLoadSucceeded {
                page: PlacedTab::Page {
                    tab: page_tab.clone(),
                },
            },
        })
        .unwrap();
    let recovered_view = rig.app.pages();
    let recovered = item(&recovered_view, &page_tab);
    assert_eq!(recovered.state, TabState::Ready);
    assert_eq!(recovered.reload, before);

    // 没有失败记录时再发：不报错，状态不变。
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::TabLoadSucceeded {
                page: PlacedTab::Page {
                    tab: page_tab.clone(),
                },
            },
        })
        .unwrap();
    assert_eq!(item(&rig.app.pages(), &page_tab).state, TabState::Ready);
}

#[tokio::test]
async fn cold_start_loading_keeps_cached_plugin_until_a_real_list_arrives() {
    let mut rig = Rig::new().await;
    let plugin_id = "app.cold";
    let page_id = "cold";
    let plugin = web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        vec![page(page_id)],
    );
    rig.core.set_lists(vec![vec![plugin]]);
    rig.connected().await;
    wait_pages(&rig, |_view| rig.app.plugins().installed.is_some()).await;
    let page_tab = tab(plugin_id, Some(page_id));
    wait_my_app(&rig, &page_tab).await;
    std::fs::remove_file(rig.data_dir().join("installed-plugins.json")).unwrap();
    rig.core.set_lists(vec![Vec::new()]);
    rig.reopen();
    // 列表还没读到：我的应用行按缓存的标题和图标显示，红点不乱亮。
    let sidebar = rig.app.plugins().sidebar;
    assert_eq!(sidebar.apps.len(), 1);
    assert_eq!(sidebar.apps[0].title, "标题 app.cold");

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshPlugins,
        })
        .unwrap();
    let removed = wait_pages(&rig, |view| view.uninstalled == ["标题 app.cold"]).await;
    assert!(removed.my_app_candidates.is_empty());
    assert_eq!(removed.uninstalled, vec!["标题 app.cold"]);
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::DismissUninstalledTabs,
        })
        .unwrap();
    assert!(rig.app.pages().uninstalled.is_empty());
}
