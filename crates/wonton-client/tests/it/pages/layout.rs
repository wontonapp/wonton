//! 页面布局跟随清单，未知取值用 inset。

use super::*;

#[tokio::test]
async fn layout_follows_the_manifest_and_unknown_values_use_inset() {
    let rig = Rig::new().await;
    let plugin_id = "app.layout";
    let page_id = "edge";
    let mut declared = page(page_id);
    declared.layout = TabLayout::EdgeToEdge;
    let mut unknown = page("unknown");
    unknown.layout = TabLayout::Other;
    rig.core.set_lists(vec![vec![web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        vec![declared, unknown],
    )]]);
    rig.connected().await;
    wait_pages(&rig, |_view| rig.app.plugins().installed.is_some()).await;

    let page_tab = tab(plugin_id, Some(page_id));
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::OpenPage {
                tab: page_tab.clone(),
            },
        })
        .unwrap();
    assert_eq!(
        item(&rig.app.pages(), &page_tab).url.as_deref(),
        Some(&*format!("http://{plugin_id}.wonton.localhost/{page_id}"))
    );
    assert_eq!(
        item(&rig.app.pages(), &page_tab).layout,
        TabLayout::EdgeToEdge
    );

    let unknown_tab = tab(plugin_id, Some("unknown"));
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::OpenPage {
                tab: unknown_tab.clone(),
            },
        })
        .unwrap();
    assert_eq!(
        item(&rig.app.pages(), &unknown_tab).layout,
        TabLayout::Inset
    );
}
