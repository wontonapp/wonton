//! 页面测试共用的等待、开页和页面 rig 夹具。

use super::*;

pub(super) async fn wait_pages(
    rig: &Rig,
    mut ready: impl FnMut(&PagesViewModel) -> bool,
) -> PagesViewModel {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let view = rig.app.pages();
        if ready(&view) {
            return view;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "等待页面状态超时：{view:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

pub(super) async fn wait_plugin_status(rig: &Rig, id: &str, status: PluginState) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let view = rig.app.plugins();
        if view.installed.as_ref().is_some_and(|installed| {
            installed
                .plugins
                .iter()
                .find(|plugin| plugin.id == id)
                .is_some_and(|plugin| plugin.status == status)
        }) {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "等待插件 {id} 状态 {status:?} 超时：{view:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// 打开一个页面并等它的状态就绪；栈里就有了这一页。
pub(super) async fn open_ready(rig: &Rig, page_tab: &TabRef, state: TabState) -> PagesViewModel {
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::OpenPage {
                tab: page_tab.clone(),
            },
        })
        .unwrap();
    wait_pages(rig, |view| item(view, page_tab).state == state).await
}

pub(super) async fn wait_my_app(rig: &Rig, page_tab: &TabRef) {
    let id = page_tab_plugin_id(page_tab);
    rig.wait_for(|view| {
        view.sidebar
            .apps
            .iter()
            .any(|app| app.plugin_id.as_deref() == Some(id))
    })
    .await;
}

pub(super) fn page_tab_plugin_id(tab: &TabRef) -> &str {
    match tab {
        TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => plugin_id,
        _ => unreachable!("tests only pin plugin pages"),
    }
}

pub(super) async fn connected_page_rig(
    plugin_id: &str,
    page_id: &str,
) -> (Rig, TabRef, InstalledPlugin) {
    let rig = Rig::new().await;
    let plugin = web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        vec![page(page_id)],
    );
    rig.core.set_lists(vec![vec![plugin.clone()]]);
    rig.connected().await;
    wait_pages(&rig, |_view| rig.app.plugins().installed.is_some()).await;
    let page_tab = tab(plugin_id, Some(page_id));
    wait_my_app(&rig, &page_tab).await;
    open_ready(&rig, &page_tab, TabState::Ready).await;
    // 开页面会补一次列表；等它落地，后面测试设的列表节奏才不被它打乱。
    let before = rig
        .core
        .seen(&axum::http::Method::GET, "/_wonton/api/plugins")
        .len();
    let deadline = Instant::now() + Duration::from_secs(5);
    while rig
        .core
        .seen(&axum::http::Method::GET, "/_wonton/api/plugins")
        .len()
        == before
    {
        assert!(Instant::now() < deadline, "开页面的补取没有发出");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    (rig, page_tab, plugin)
}
