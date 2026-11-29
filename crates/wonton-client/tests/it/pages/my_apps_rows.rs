//! 我的应用行的添加、排序与移除。

use super::*;

#[tokio::test]
async fn my_apps_add_remove_move_rules_and_sidebar_rows() {
    let rig = Rig::new().await;
    let plugin_id = "app.pages";
    let pages = vec![page("one"), page("two"), page("three"), page("four")];
    rig.core.set_lists(vec![vec![web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        pages,
    )]]);
    rig.connected().await;
    wait_pages(&rig, |_view| rig.app.plugins().installed.is_some()).await;

    let one = tab(plugin_id, Some("one"));
    let two = tab(plugin_id, Some("two"));
    wait_my_app(&rig, &one).await;
    assert_invalid(rig.app.dispatch(Action::Pages {
        action: wonton_protocol::PageAction::AddMyApp {
            app: MyAppRef::Plugin {
                plugin_id: plugin_id.to_owned(),
            },
            title: None,
            index: None,
        },
    }));

    // 加进来的行就是侧边栏的“我的应用”行，开着这个插件的第一页。
    let sidebar = rig.app.plugins().sidebar;
    assert_eq!(sidebar.apps.len(), 1);
    assert_eq!(sidebar.apps[0].plugin_id.as_deref(), Some(plugin_id));
    assert_eq!(
        sidebar.apps[0].open,
        wonton_client::SidebarOpen::Page { tab: one.clone() }
    );

    // 排序和越界。
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::AddMyApp {
                app: MyAppRef::Page { tab: two.clone() },
                title: Some("页面二".to_owned()),
                index: None,
            },
        })
        .unwrap();
    let titles: Vec<String> = rig
        .app
        .plugins()
        .sidebar
        .apps
        .iter()
        .map(|app| app.title.clone())
        .collect();
    assert_eq!(
        titles,
        vec!["标题 app.pages".to_owned(), "页面二".to_owned()]
    );
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::MoveMyApp {
                app: MyAppRef::Page { tab: two.clone() },
                index: 0,
            },
        })
        .unwrap();
    assert_eq!(rig.app.plugins().sidebar.apps[0].tab.as_ref(), Some(&two));
    assert_invalid(rig.app.dispatch(Action::Pages {
        action: wonton_protocol::PageAction::MoveMyApp {
            app: MyAppRef::Page { tab: two.clone() },
            index: 5,
        },
    }));
}

#[tokio::test]
async fn removing_my_app_rows_updates_the_sidebar_and_candidates() {
    let rig = Rig::new().await;
    let plugin_id = "app.pages";
    let pages = vec![page("one"), page("two"), page("three"), page("four")];
    rig.core.set_lists(vec![vec![web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        pages,
    )]]);
    rig.connected().await;
    wait_pages(&rig, |_view| rig.app.plugins().installed.is_some()).await;

    let one = tab(plugin_id, Some("one"));
    let two = tab(plugin_id, Some("two"));
    let three = tab(plugin_id, Some("three"));
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::AddMyApp {
                app: MyAppRef::Page { tab: two.clone() },
                title: Some("页面二".to_owned()),
                index: None,
            },
        })
        .unwrap();
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::MoveMyApp {
                app: MyAppRef::Page { tab: two.clone() },
                index: 0,
            },
        })
        .unwrap();

    // 移除再移除报错。
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::RemoveMyApp {
                app: MyAppRef::Page { tab: three.clone() },
            },
        })
        .unwrap_err();

    // 移除插件行：页面行（页面二）还在，插件的页面回到候选里。
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::RemoveMyApp {
                app: MyAppRef::Plugin {
                    plugin_id: plugin_id.to_owned(),
                },
            },
        })
        .unwrap();
    let after = rig.app.plugins().sidebar;
    assert_eq!(after.apps.len(), 1);
    assert_eq!(after.apps[0].tab.as_ref(), Some(&two));
    assert!(after.more_apps);
    assert!(
        rig.app
            .pages()
            .my_app_candidates
            .iter()
            .any(|candidate| candidate.tab == one)
    );

    // 移除最后一个页面行：全空，全部页面回候选。
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::RemoveMyApp {
                app: MyAppRef::Page { tab: two },
            },
        })
        .unwrap();
    assert!(rig.app.plugins().sidebar.apps.is_empty());
    assert!(rig.app.plugins().sidebar.more_apps);
    let candidates = rig.app.pages().my_app_candidates;
    assert!(candidates.iter().any(|candidate| candidate.tab == one));
    assert!(candidates.iter().any(|candidate| candidate.tab == three));
}
