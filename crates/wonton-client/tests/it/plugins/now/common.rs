//! 共享夹具：可升级的插件、网页、带新权限的预览、核心应答和确认提取。

use super::*;

pub(super) const PHOTOS: &str = "app.photos";

/// 装着的插件带一个可升到的版本和网页：能进侧边栏，也能一键升级。
pub(super) fn upgradable(id: &str) -> InstalledPlugin {
    let mut plugin = running(id);
    plugin.web_url = Some(format!("http://{id}.wonton.localhost/"));
    plugin.upgrade = Some(UpgradeOffer {
        version: "2.0.0".to_owned(),
        release_notes: None,
        permissions_changed: false,
    });
    plugin
}

pub(super) fn web_page(id: &str) -> InstalledPlugin {
    let mut plugin = running(id);
    plugin.web_url = Some(format!("http://{id}.wonton.localhost/"));
    plugin
}

/// 新增了权限的升级预览：要主人拿主意。
pub(super) fn asking_preview(id: &str) -> InstallPreview {
    let mut asked = preview(id);
    asked.permissions[0].added = true;
    asked
}

pub(super) fn answer_json(rig: &Rig, method: Method, path: String, value: &impl serde::Serialize) {
    rig.core.answer(
        method,
        &path,
        Canned(200, serde_json::to_string(value).unwrap()),
    );
}

pub(super) fn upgrade_preview_path(id: &str) -> String {
    format!("/_wonton/api/plugins/{id}/upgrade/preview")
}

pub(super) fn upgrade_path(id: &str) -> String {
    format!("/_wonton/api/plugins/{id}/upgrade")
}

pub(super) async fn connected_with_store(rig: &Rig) {
    rig.connect();
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshStore { force: false },
        })
        .unwrap();
    rig.wait_for(|view| view.installed.is_some() && view.store.is_some())
        .await;
}

pub(super) fn taking_confirmation(view: &PluginsViewModel, id: &str) -> InstallPreview {
    let Some(StoreConfirmation::Upgrade { preview }) = view.confirmation.as_ref() else {
        panic!("要有一条升级确认：{:?}", view.confirmation)
    };
    assert_eq!(preview.id, id);
    preview.clone()
}
