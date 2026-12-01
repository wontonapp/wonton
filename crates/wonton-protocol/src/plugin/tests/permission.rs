//! 权限行的线格式：不认识的权限等级落到 `Other`，可选权限和授权记录原样往返。

use serde_json::json;

use super::*;

#[test]
fn permission_risk_keeps_unknown_values_safe() {
    let old_line: PermissionLine = serde_json::from_value(json!({
        "permission": "models",
        "text": "使用模型网关",
        "supported": true,
        "added": false,
    }))
    .unwrap();
    assert_eq!(old_line.risk, None);
    let future_line: PermissionLine = serde_json::from_value(json!({
        "permission": "network.host",
        "text": "使用宿主的网络",
        "risk": "critical",
        "supported": true,
        "added": false,
    }))
    .unwrap();
    assert_eq!(future_line.risk, Some(PermissionRisk::Other));
}

#[test]
fn permission_risk_and_notice_keep_wire_values() {
    let line = PermissionLine {
        permission: "docker.socket".into(),
        text: "访问 Docker socket".into(),
        risk: Some(PermissionRisk::Highest),
        notice: Some("这个插件能控制整台主机".into()),
        supported: true,
        added: true,
        optional: true,
        enabled: true,
        off_loss: Some("看不到每个容器的占用".into()),
        opened: Some(PermissionOpened {
            since: 1_760_000_000,
            bot: Some(PluginWriter {
                plugin_id: "app.hermes".into(),
                title: "Hermes".into(),
            }),
        }),
    };
    assert_eq!(round_trip(&line), line);
    assert_eq!(
        serde_json::to_value(&line).unwrap()["opened"]["bot"]["plugin_id"],
        json!("app.hermes")
    );
    let update = PermissionUpdate { enabled: true };
    assert_eq!(round_trip(&update), update);
    assert_eq!(
        serde_json::to_value(PermissionRisk::VeryHigh).unwrap(),
        json!("very_high")
    );
}
