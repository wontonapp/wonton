//! 打开页面不算选中；换服务器清掉插件行和栈。

use super::*;

#[tokio::test]
async fn opening_a_page_is_not_a_selection_and_server_switch_clears_plugin_rows() {
    let rig = Rig::new().await;
    let plugin_id = "app.switch";
    let plugin = web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        vec![page("full")],
    );
    rig.core.set_lists(vec![vec![plugin]]);
    rig.connected().await;
    wait_pages(&rig, |_view| rig.app.plugins().installed.is_some()).await;
    let page_tab = tab(plugin_id, Some("full"));
    wait_my_app(&rig, &page_tab).await;
    open_ready(&rig, &page_tab, TabState::Ready).await;
    assert_eq!(rig.app.pages().stack.len(), 1);

    // 换到另一台服务器：绑在插件上的行跟着走，栈清空，回到根。
    let other = FakeHome::start(vec![rig.device()]).await;
    other.core.set_lists(vec![Vec::new()]);
    rig.connect_to(other.ticket());
    let switched = wait_pages(&rig, |view| {
        view.stack.is_empty()
            && view.tab == BarEntry::Agent
            && rig.app.plugins().sidebar.apps.is_empty()
    })
    .await;
    assert!(switched.uninstalled.is_empty());
    assert_eq!(switched.tab, BarEntry::Agent);
}
