//! 整份文档跨版本的线格式：新核心多出的取值落到 `Other`，旧核心缺的字段读成默认值。

use serde_json::json;

use super::*;
use crate::TabLayout;
use crate::plugin::hint::{PluginHint, PluginHintCategory};

#[test]
fn values_from_a_newer_core_still_parse() {
    let parse = |value| serde_json::from_value::<StoreItem>(value).unwrap();
    let mut item = serde_json::to_value(&store().official.plugins[0]).unwrap();
    item["kind"] = json!("widget");
    item["trust"] = json!("verified");
    item["added_in_a_later_version"] = json!(true);
    let item = parse(item);
    assert_eq!(item.kind, PluginKind::Other);
    assert_eq!(item.trust, PluginTrust::Unknown);

    let state: PluginState = serde_json::from_value(json!({"state": "hibernating"})).unwrap();
    assert_eq!(state, PluginState::Unknown);
    let state: PluginState =
        serde_json::from_value(json!({"state": "running", "health": "degrading"})).unwrap();
    assert_eq!(
        state,
        PluginState::Running {
            health: PluginHealth::Unknown
        }
    );
    let failure: StoreFailure = serde_json::from_value(json!("quota_exceeded")).unwrap();
    assert_eq!(failure, StoreFailure::Other);

    let mut plugin = serde_json::to_value(installed()).unwrap();
    plugin["tabs"][0]["layout"] = json!("sidebar");
    let plugin: InstalledPlugin = serde_json::from_value(plugin).unwrap();
    assert_eq!(plugin.tabs[0].layout, TabLayout::Other);

    // 老客户端的文档里没有可选权限的字段：落到默认值，也就是“必需、关着”。
    let mut line =
        serde_json::to_value(permission("docker.socket", "访问 Docker socket", None)).unwrap();
    for key in ["optional", "enabled", "off_loss", "opened"] {
        line.as_object_mut().unwrap().remove(key);
    }
    let line: PermissionLine = serde_json::from_value(line).unwrap();
    assert!(!line.optional);
    assert!(!line.enabled);
    assert!(line.off_loss.is_none());
    assert!(line.opened.is_none());

    let mut plugin = serde_json::to_value(installed()).unwrap();
    plugin
        .as_object_mut()
        .unwrap()
        .remove("enabled_root_permissions");
    let plugin: InstalledPlugin = serde_json::from_value(plugin).unwrap();
    assert!(plugin.enabled_root_permissions.is_empty());

    let request: InstallRequest = serde_json::from_value(json!({
        "source": "github:example/wonton-immich",
        "digest": "sha256:abc",
        "grant": [],
    }))
    .unwrap();
    assert!(request.enabled_permissions.is_empty());

    // 许可证同样是后加的字段：老核心不给时是空的。
    let mut old_item = serde_json::to_value(&store().official.plugins[0]).unwrap();
    for key in ["license", "license_url"] {
        old_item.as_object_mut().unwrap().remove(key);
    }
    let old_item: StoreItem = serde_json::from_value(old_item).unwrap();
    assert!(old_item.license.is_none());
    assert!(old_item.license_url.is_none());

    let mut older = serde_json::to_value(preview()).unwrap();
    older.as_object_mut().unwrap().remove("secret_inputs");
    for key in ["license", "license_url"] {
        older.as_object_mut().unwrap().remove(key);
    }
    let older: InstallPreview = serde_json::from_value(older).unwrap();
    assert!(
        older.secret_inputs.is_empty(),
        "旧核心没有这个字段，没有要填的"
    );
    assert!(older.license.is_none());
    assert!(older.license_url.is_none());

    let mut shown = serde_json::to_value(detail()).unwrap();
    shown["hints"] = json!([{"category": "model_pool_drained", "detail": "x"}]);
    for key in ["license", "license_url"] {
        shown.as_object_mut().unwrap().remove(key);
    }
    let bare: PluginDetail = serde_json::from_value(shown.clone()).unwrap();
    assert!(bare.license.is_none());
    assert!(bare.license_url.is_none());
    let shown: PluginDetail = serde_json::from_value(shown).unwrap();
    assert_eq!(
        shown.hints,
        vec![PluginHint {
            category: PluginHintCategory::Other,
            detail: Some("x".into()),
            provider: None,
            capability: None,
        }]
    );
}

#[test]
fn tunnel_ports_from_an_older_or_newer_core_still_parse() {
    let mut older = serde_json::to_value(installed()).unwrap();
    older.as_object_mut().unwrap().remove("tunnel_ports");
    let older: InstalledPlugin = serde_json::from_value(older).unwrap();
    assert!(older.tunnel_ports.is_empty());

    let mut newer = serde_json::to_value(installed()).unwrap();
    newer["tunnel_ports"] = json!([
        {"port": 47998, "protocol": "udp"},
        {"port": 47999, "protocol": "future_transport", "label": "x"},
    ]);
    let newer: InstalledPlugin = serde_json::from_value(newer).unwrap();
    let protocols: Vec<_> = newer.tunnel_ports.iter().map(|p| p.protocol).collect();
    assert_eq!(
        protocols,
        [crate::PortProtocol::Udp, crate::PortProtocol::Other]
    );
}
