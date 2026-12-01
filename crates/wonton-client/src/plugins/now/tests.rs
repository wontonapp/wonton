use wonton_protocol::{
    CardLine, InstallPreview, MissingCapability, PermissionLine, PermissionRisk, PluginDevice,
    PluginDeviceKind, PluginKind, WidgetCapability, WidgetCapabilityLevel,
};

use super::confirm::needs_confirmation;

/// 预览里的判定规则是写进 ADR-0017 的约定，这里逐条钉住。
#[test]
fn one_tap_installs_without_a_page_when_there_is_nothing_to_decide() {
    let plain = preview();
    assert!(!needs_confirmation(&plain, false));
    assert!(!needs_confirmation(&plain, true));
}

#[test]
fn one_tap_asks_when_the_owner_must_decide() {
    let ask = |mut preview: InstallPreview, upgrade: bool| {
        preview.digest = format!("{}-{}", preview.digest, upgrade);
        needs_confirmation(&preview, upgrade)
    };
    assert!(ask(
        preview_with(|p| p.blocked = Some("架构不符".into())),
        false
    ));
    assert!(ask(
        preview_with(|p| p.missing_profile = Some("缺邮箱".into())),
        false
    ));
    // 设备选择只有真的有设备可挑时才要主人看；空列表没有可挑的。
    assert!(ask(
        preview_with(|p| {
            p.devices = Some(vec![PluginDevice {
                id: "usb-1".into(),
                name: "USB 摄像头".into(),
                target: "/dev/video0".into(),
                service: "camera".into(),
                optional: false,
                kind: PluginDeviceKind::Serial,
                system: false,
                chosen: false,
            }])
        }),
        false
    ));
    // 缺 requires（要一起装的提供方）：主人得看到，不挑就装不上。
    assert!(ask(
        preview_with(|p| {
            p.missing_requires = vec![MissingCapability {
                capability: "model".into(),
                third_party: false,
                providers: Vec::new(),
            }]
        }),
        false
    ));
    assert!(ask(preview_with(|p| p.permissions[0].added = true), true));
    assert!(ask(
        preview_with(|p| p.permissions[0].supported = false),
        false
    ));
    assert!(ask(
        preview_with(|p| p.permissions[0].risk = Some(PermissionRisk::High)),
        false
    ));
    assert!(!ask(
        preview_with(|p| p.permissions[0].risk = Some(PermissionRisk::High)),
        true
    ));
    assert!(ask(
        preview_with(|p| p.notices = vec![CardLine {
            text: "占内存".into(),
            emphasis: true
        }]),
        false
    ));
    assert!(!ask(
        preview_with(|p| p.notices = vec![CardLine {
            text: "要 2 GB 内存".into(),
            emphasis: false
        }]),
        false
    ));
}

#[test]
fn a_widget_page_asks_on_install_and_when_capabilities_grow() {
    let capability = || WidgetCapability {
        capability: "org.matrix.msc2762.send.state_event:m.room.member".into(),
        level: WidgetCapabilityLevel::High,
        added: false,
    };
    // 新装：能把网页当 widget 打开就要主人看过能力，不分级别。
    assert!(needs_confirmation(
        &preview_with(|p| p.widget_capabilities = vec![capability()]),
        false
    ));
    // 更新：能力没变不用再问，变多了才问。
    assert!(!needs_confirmation(
        &preview_with(|p| p.widget_capabilities = vec![capability()]),
        true
    ));
    assert!(needs_confirmation(
        &preview_with(|p| p.widget_capabilities = vec![WidgetCapability {
            added: true,
            ..capability()
        }]),
        true
    ));
}

fn preview() -> InstallPreview {
    InstallPreview {
        source: Some("github:owner/app.photos@v1.0.0".into()),
        commit: None,
        digest: "sha256:abc".into(),
        plan: "opaque-install-plan".into(),
        id: "app.photos".into(),
        title: "Photos".into(),
        subtitle: None,
        summary: String::new(),
        license: None,
        license_url: None,
        version: "1.0.0".into(),
        kind: PluginKind::App,
        runtime: Default::default(),
        security_tier: None,
        remote: None,
        scope_choices: Vec::new(),
        has_bot: false,
        icon: None,
        trust: wonton_protocol::PluginTrust::Official,
        provider: None,
        via_index: None,
        written_by: None,
        author: None,
        widget_capabilities: Vec::new(),
        permissions: vec![PermissionLine {
            permission: "storage.share.photos:read".into(),
            text: "读共享文件夹".into(),
            risk: None,
            notice: None,
            supported: true,
            added: false,
            optional: false,
            enabled: false,
            off_loss: None,
            opened: None,
        }],
        secret_inputs: Vec::new(),
        settings: None,
        notices: Vec::new(),
        missing_requires: Vec::new(),
        missing_wants: Vec::new(),
        wanting_plugins: Vec::new(),
        connected_plugins: Vec::new(),
        upgrade_connects: false,
        upgrade_from: None,
        release_notes: None,
        missing_profile: None,
        blocked: None,
        blocked_category: None,
        devices: None,
        lan_webui: None,
        always_allowed: Vec::new(),
        audience: None,
        install_gate: wonton_protocol::Gate::Allow,
        install_providers: Vec::new(),
    }
}

fn preview_with(change: impl FnOnce(&mut InstallPreview)) -> InstallPreview {
    let mut preview = preview();
    change(&mut preview);
    preview
}
