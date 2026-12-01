use super::*;
use crate::{CardLine, LanPort, LanProtocol};

fn preview_device() -> PluginDevice {
    PluginDevice {
        id: "usb-1".into(),
        name: "Zigbee 棒".into(),
        target: "/dev/zigbee".into(),
        service: "homeassistant".into(),
        optional: true,
        kind: PluginDeviceKind::Serial,
        system: false,
        chosen: false,
    }
}

pub(crate) fn preview() -> InstallPreview {
    InstallPreview {
        source: Some("github:someone/wonton-samba@v1.0.0".into()),
        commit: Some("0123456789abcdef0123456789abcdef01234567".into()),
        digest: format!("sha256:{}", "cd".repeat(32)),
        plan: "consumer-plan".into(),
        audience: None,
        install_gate: crate::Gate::Allow,
        install_providers: Vec::new(),
        id: "app.samba".into(),
        title: "Samba".into(),
        subtitle: None,
        summary: "局域网文件共享".into(),
        version: "1.0.0".into(),
        kind: PluginKind::App,
        runtime: PluginRuntime::Compose,
        security_tier: Some(SecurityTier::High),
        remote: None,
        scope_choices: vec![],
        has_bot: false,
        icon: None,
        trust: PluginTrust::Community,
        provider: Some("github.com/someone/wonton-samba".into()),
        via_index: None,
        written_by: Some(PluginWriter {
            plugin_id: "app.hermes".into(),
            title: "Hermes".into(),
        }),
        author: None,
        license: Some("LicenseRef-Samba-Share".into()),
        license_url: Some("https://example.com/license".into()),
        permissions: vec![
            permission(
                "storage.share.documents:write",
                "读写共享文件夹 documents",
                None,
            ),
            permission(
                "network.host",
                "使用宿主的网络（很高权限）",
                Some(PermissionRisk::VeryHigh),
            ),
        ],
        widget_capabilities: vec![WidgetCapability {
            capability: "org.matrix.msc2762.receive.event:m.room.message".into(),
            level: WidgetCapabilityLevel::High,
            added: false,
        }],
        secret_inputs: vec![SecretInput {
            name: "brave_key".into(),
            title: "Brave Search API key".into(),
            description: Some("Free tier has 2,000 queries a month".into()),
            url: Some("https://api-dashboard.search.brave.com/app/keys".into()),
            required: true,
        }],
        settings: None,
        notices: vec![CardLine {
            text: "云吞没有审核过这个应用，代码和镜像由 someone 提供".into(),
            emphasis: true,
        }],
        missing_requires: vec![MissingCapability {
            capability: "jellyfin".into(),
            third_party: false,
            providers: vec![CapabilityProvider {
                id: "app.jellyfin".into(),
                title: "Jellyfin".into(),
                source: "github:example/wonton-jellyfin".into(),
                high_privilege: false,
            }],
        }],
        missing_wants: vec![MissingCapability {
            capability: "x-acme.ledger".into(),
            third_party: true,
            providers: Vec::new(),
        }],
        wanting_plugins: Vec::new(),
        connected_plugins: Vec::new(),
        upgrade_connects: false,
        upgrade_from: None,
        release_notes: None,
        missing_profile: None,
        blocked: None,
        blocked_category: None,
        devices: Some(vec![preview_device()]),
        lan_webui: Some(LanWebuiOffer {
            ports: vec![LanPort {
                port: 8080,
                protocol: LanProtocol::Tcp,
            }],
            risk: "局域网里的设备，以及这台主机上能出网的插件，不用密码就能以你的身份打开它".into(),
            enabled: false,
            client: None,
            client_problem: None,
        }),
        always_allowed: vec![BotSwitch {
            caller: "app.hermes".into(),
            name: "Hermes".into(),
            enabled: true,
        }],
    }
}
