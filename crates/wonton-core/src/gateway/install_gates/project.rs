//! 详情、预览和商店条目按人投影。

use wonton_protocol::{Gate, InstallPreview};

use super::super::plugin_audience;
use super::super::{Gateway, Person};

/// 详情页按人投影：`scope` 只给能装卸的人，`installable` 按 `AskAdmin` 收紧，
/// 开放范围只有主人能改、别人只拿到风险类别；分享只给有“分享”权限的人。
pub(crate) fn project_detail(
    gateway: &Gateway,
    person: &Person,
    id: &str,
    detail: &mut wonton_protocol::PluginDetail,
) {
    let permissions = gateway.permissions(person);
    let gate = permissions.install_apps;
    detail.install_gate = gate;
    detail.installable = gate == Gate::Allow;
    if gate != Gate::Allow {
        detail.scope = None;
    }
    let installed = detail.installed.is_some();
    if let Some(view) = detail.audience.as_mut() {
        plugin_audience::populate(gateway, person, id, installed, view);
        if !person.is_owner() {
            view.choices.clear();
        }
    }
    if !permissions.allows(wonton_protocol::PermissionItem::ShareApps) {
        detail.shares = None;
    }
}

pub(crate) fn project_preview(gateway: &Gateway, person: &Person, preview: &mut InstallPreview) {
    preview.install_gate = gateway.permissions(person).install_apps;
    if !person.is_owner() {
        preview.audience = preview.audience.take().map(|mut view| {
            view.choices.clear();
            view
        });
    }
}

pub(crate) fn project_store(
    gateway: &Gateway,
    person: &Person,
    item: &mut wonton_protocol::StoreItem,
) {
    let gate = gateway.permissions(person).install_apps;
    item.install_gate = gate;
    item.installable = gate == Gate::Allow;
}
