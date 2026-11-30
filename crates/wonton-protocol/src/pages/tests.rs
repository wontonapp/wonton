use serde::Serialize;
use serde::de::DeserializeOwned;

use super::*;
use crate::{Action, PageAction, PluginIcon, PluginImage};

fn page() -> TabRef {
    TabRef::Plugin {
        plugin_id: "app.example.feed".into(),
        page: Some("feed".into()),
    }
}

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: T) {
    let json = serde_json::to_value(&value).unwrap();
    assert_eq!(serde_json::from_value::<T>(json).unwrap(), value);
}

fn sample_page(state: TabState, icon: TabIcon) -> TabPage {
    TabPage {
        native: None,
        title: "动态".into(),
        icon,
        url: Some("http://app-example-feed.wonton.localhost:8480/feed".into()),
        layout: TabLayout::EdgeToEdge,
        state,
        reload: 2,
        opens_in_browser: true,
    }
}

/// 老 `layout.json` 和账号数据里的 `{"type":"chat"}` 是现在的 Rooms。
#[test]
fn the_old_chat_page_reads_as_rooms() {
    let old: TabRef = serde_json::from_value(serde_json::json!({"type": "chat"})).unwrap();
    assert_eq!(old, TabRef::Rooms);
    assert_eq!(
        serde_json::to_value(TabRef::Rooms).unwrap(),
        serde_json::json!({"type": "rooms"})
    );
}
#[test]
fn the_view_model_round_trips_through_json() {
    let image = |path: &str| PluginImage { path: path.into() };
    let monochrome = TabIcon::Monochrome {
        icon: image("/_wonton/api/images/a.png"),
        selected: Some(image("/_wonton/api/images/b.png")),
    };
    let colored = TabIcon::Plugin {
        icon: Some(PluginIcon {
            small: image("/_wonton/api/images/s.png"),
            large: image("/_wonton/api/images/l.png"),
        }),
    };
    let mut stack = Vec::new();
    for state in [
        TabState::Loading,
        TabState::Ready,
        TabState::Starting,
        TabState::Stopped,
        TabState::Upgrading,
        TabState::Uninstalling,
        TabState::Failed {
            reason: "容器停了".into(),
        },
        TabState::PageRemoved,
        TabState::LoadFailed {
            failure: TabLoadFailure::Upstream,
            status: Some(503),
            details: Some("应用的网页返回了错误（HTTP 503）。".into()),
        },
        TabState::Unknown,
    ] {
        stack.push(OpenPage {
            tab: page(),
            page: sample_page(state, monochrome.clone()),
        });
    }
    let panel = vec![crate::PanelItem {
        tab: page(),
        page: sample_page(TabState::Ready, colored),
        attention: true,
        source: crate::PanelSource::User,
        movable: true,
    }];
    round_trip(PagesViewModel {
        tab: crate::BarEntry::Agent,
        bar: crate::BarViewModel {
            items: vec![crate::BarItem {
                entry: crate::BarEntry::Agent,
                label: "Agent".into(),
                icon: crate::BarIcon::Agent,
                badge: 1,
            }],
            max_items: crate::MAX_BAR_ITEMS,
            full: false,
        },
        stack,
        uninstalled: vec!["相册".into()],
        sync_stale: true,
        bot_pin_consents: Vec::new(),
        problem: Some(PagesProblem {
            reason: Some(PagesFailure::InvalidConfig),
            message: "读不了 layout.json".into(),
        }),
        my_app_candidates: vec![TabCandidate {
            tab: page(),
            plugin: Some(CandidatePlugin {
                title: "RSS".into(),
                page_title: Some("订阅".into()),
                icon: None,
            }),
        }],
        auto_add: false,
        media_prompt: Some(TabMediaPrompt {
            plugin_id: "app.example.feed".into(),
            plugin_title: "动态".into(),
            camera: true,
            microphone: true,
        }),
        panel,
        panel_candidates: vec![],
        panel_selected: Some(page()),
    });
}

#[test]
fn page_actions_round_trip_through_json() {
    for action in [
        Action::Pages {
            action: PageAction::OpenPage { tab: page() },
        },
        Action::Pages {
            action: PageAction::ClosePage,
        },
        Action::Pages {
            action: PageAction::AddMyApp {
                app: MyAppRef::Plugin {
                    plugin_id: "app.example.feed".into(),
                },
                title: None,
                index: Some(0),
            },
        },
        Action::Pages {
            action: PageAction::RemoveMyApp {
                app: MyAppRef::Page {
                    tab: TabRef::Url {
                        url: "https://example.com/weather".into(),
                    },
                },
            },
        },
        Action::Pages {
            action: PageAction::MoveMyApp {
                app: MyAppRef::Plugin {
                    plugin_id: "app.example.feed".into(),
                },
                index: 2,
            },
        },
        Action::Pages {
            action: PageAction::SetAutoAddApps { enabled: false },
        },
        Action::Pages {
            action: PageAction::ReloadTab {
                page: crate::PlacedTab::Page { tab: page() },
            },
        },
        Action::Pages {
            action: PageAction::TabLoadFailed {
                page: crate::PlacedTab::Panel {
                    scope: crate::PanelScope::Main,
                    tab: page(),
                },
                status: Some(503),
            },
        },
        Action::Pages {
            action: PageAction::TabLoadSucceeded {
                page: crate::PlacedTab::Page { tab: page() },
            },
        },
        Action::Pages {
            action: PageAction::DismissUninstalledTabs,
        },
    ] {
        round_trip(action);
    }
}

#[test]
fn panel_actions_round_trip_through_json() {
    for action in [
        Action::Pages {
            action: PageAction::AddPanelPage {
                scope: crate::PanelScope::Main,
                tab: crate::TabRef::Url {
                    url: "https://example.com/weather".into(),
                },
            },
        },
        Action::Pages {
            action: PageAction::RemovePanelPage {
                scope: crate::PanelScope::Room {
                    room_id: "!room:home.example".into(),
                },
                tab: page(),
            },
        },
        Action::Pages {
            action: PageAction::MovePanelPage {
                scope: crate::PanelScope::Main,
                tab: page(),
                index: 1,
            },
        },
        Action::Pages {
            action: PageAction::SelectPanelPage {
                scope: crate::PanelScope::Main,
                tab: page(),
            },
        },
        Action::Pages {
            action: PageAction::PinCurrentPage {
                url: "https://app.example.wonton.localhost/stats".into(),
                title: Some("本月统计".into()),
                to: crate::PinTarget::Panel {
                    scope: crate::PanelScope::Main,
                },
            },
        },
    ] {
        round_trip(action);
    }
}

#[test]
fn layout_has_no_place_for_a_display_mode() {
    let icon = serde_json::json!({"path": "/_wonton/api/images/i.png"});
    let tab: PluginTab = serde_json::from_value(
        serde_json::json!({"id": "feed", "title": "动态", "icon": icon, "path": "/feed", "layout": "inset"}),
    )
    .unwrap();
    assert_eq!(tab.layout, TabLayout::Inset);
    let modern: PluginTab = serde_json::from_value(serde_json::json!({
        "id": "feed", "title": "动态", "icon": icon, "path": "/feed", "layout": "edge_to_edge"
    }))
    .unwrap();
    assert_eq!(modern.layout, TabLayout::EdgeToEdge);
    let unknown: PluginTab = serde_json::from_value(serde_json::json!({
        "id": "feed", "title": "动态", "icon": icon, "path": "/feed", "layout": "float"
    }))
    .unwrap();
    assert_eq!(unknown.layout, TabLayout::Other);
    // 带栏时代的 `display` 不再是字段：写进来也不影响读取。
    let legacy: PluginTab = serde_json::from_value(serde_json::json!({
        "id": "feed", "title": "动态", "icon": icon, "path": "/feed", "layout": "edge_to_edge", "display": "fullscreen"
    }))
    .unwrap();
    assert_eq!(legacy.layout, TabLayout::EdgeToEdge);
}

#[test]
fn page_problem_accepts_missing_and_unknown_failure_categories() {
    let old: PagesProblem = serde_json::from_value(serde_json::json!({
        "message": "problem"
    }))
    .unwrap();
    assert_eq!(old.reason, None);
    let newer: PagesProblem = serde_json::from_value(serde_json::json!({
        "message": "problem", "reason": "future_failure"
    }))
    .unwrap();
    assert_eq!(newer.reason, Some(PagesFailure::Other));
}

#[test]
fn native_pages_this_build_does_not_know_stay_as_other() {
    let known: NativePage = serde_json::from_value(serde_json::json!("photos")).unwrap();
    assert_eq!(known, NativePage::Photos);
    let unknown: NativePage = serde_json::from_value(serde_json::json!("books")).unwrap();
    assert_eq!(unknown, NativePage::Other("books".into()));
    assert_eq!(
        serde_json::to_value(&unknown).unwrap(),
        serde_json::json!("books")
    );

    let mut page =
        serde_json::to_value(sample_page(TabState::Ready, TabIcon::Plugin { icon: None })).unwrap();
    page.as_object_mut().unwrap().remove("native");
    let older: TabPage = serde_json::from_value(page).unwrap();
    assert_eq!(older.native, None);
}
