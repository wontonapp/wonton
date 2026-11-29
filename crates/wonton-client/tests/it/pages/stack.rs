//! 根页面与栈的不变量，关闭与重开页面。

use super::*;

#[tokio::test]
async fn defaults_root_stack_and_my_apps_invariants() {
    let rig = Rig::new().await;
    rig.connected().await;
    let initial = wait_pages(&rig, |view| view.tab == BarEntry::Agent).await;
    // 配对后的根页面是 Agent 会话列表；栈里还没有页面。
    assert_eq!(initial.tab, BarEntry::Agent);
    assert!(initial.stack.is_empty());
    assert!(initial.my_app_candidates.is_empty());
    assert!(initial.auto_add);

    let plugin_id = "app.web";
    rig.core.set_lists(vec![vec![web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        Vec::new(),
    )]]);
    rig.connected().await;
    wait_pages(&rig, |_view| rig.app.plugins().installed.is_some()).await;

    let plugin_tab = tab(plugin_id, None);
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::OpenPage {
                tab: plugin_tab.clone(),
            },
        })
        .unwrap();
    let opened = rig.app.pages();
    assert_eq!(opened.stack.len(), 1);
    assert_eq!(opened.stack[0].tab, plugin_tab);
    let page = &opened.stack[0];
    assert!(matches!(page.page.icon, TabIcon::Plugin { .. }));
    assert_eq!(page.page.layout, TabLayout::Inset);

    // 根页面一路弹回根；关掉最后一页也回到根。
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::SelectBarItem {
                entry: BarEntry::Agent,
            },
        })
        .unwrap();
    assert!(rig.app.pages().stack.is_empty());

    // 打不开的页面拒绝：没装的插件。
    assert_invalid(rig.app.dispatch(Action::Pages {
        action: wonton_protocol::PageAction::OpenPage {
            tab: tab("app.missing", None),
        },
    }));
    // 我的应用不收内置页：Agent 和收件箱是根页，不是能加的行。
    assert_invalid(rig.app.dispatch(Action::Pages {
        action: wonton_protocol::PageAction::AddMyApp {
            app: MyAppRef::Page { tab: TabRef::Rooms },
            title: None,
            index: None,
        },
    }));
    assert_invalid(rig.app.dispatch(Action::Pages {
        action: wonton_protocol::PageAction::MoveMyApp {
            app: MyAppRef::Plugin {
                plugin_id: plugin_id.to_owned(),
            },
            index: 4,
        },
    }));
}

#[tokio::test]
async fn closing_pages_pops_in_order_and_reopening_is_the_same_instance() {
    let (rig, page_tab, _) = connected_page_rig("app.stack", "home").await;
    let other = TabRef::PluginPath {
        plugin_id: "app.stack".to_owned(),
        path: "/other".to_owned(),
    };
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::OpenPage { tab: other.clone() },
        })
        .unwrap();
    let stack: Vec<TabRef> = rig
        .app
        .pages()
        .stack
        .iter()
        .map(|open: &OpenPage| open.tab.clone())
        .collect();
    assert_eq!(stack, vec![page_tab.clone(), other.clone()]);

    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::ClosePage,
        })
        .unwrap();
    assert_eq!(rig.app.pages().stack.len(), 1);
    assert_eq!(rig.app.pages().stack[0].tab, page_tab);

    // 再打开同一页：还是栈里那一份，不新建。
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::OpenPage { tab: other },
        })
        .unwrap();
    assert_eq!(rig.app.pages().stack.len(), 2);
}
