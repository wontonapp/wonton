use super::*;
use crate::{PluginTab, TabLayout};

pub(crate) fn installed() -> InstalledPlugin {
    InstalledPlugin {
        bot_danger_can_toggle: false,
        bot_shared: false,
        bot_danger: false,
        chat: Default::default(),
        id: "app.immich.photos".into(),
        title: "相册".into(),
        subtitle: None,
        summary: "照片备份、人脸与语义搜索".into(),
        version: "2.0.0".into(),
        revision: "opaque:revision/版本-2".into(),
        kind: PluginKind::App,
        runtime: PluginRuntime::Compose,
        icon: Some(icon("ab")),
        trust: PluginTrust::Official,
        source: Some("github:example/wonton-immich@v2.0.0".into()),
        provider: Some("github.com/example/wonton-immich".into()),
        via_index: None,
        written_by: Some(PluginWriter {
            plugin_id: "app.hermes".into(),
            title: "Hermes".into(),
        }),
        status: PluginState::Running {
            health: PluginHealth::Healthy,
        },
        web_url: Some("http://app-immich-photos.wonton.localhost:8480".into()),
        cross_origin_isolated: false,
        link_url: None,
        declares_tools: true,
        tabs: vec![PluginTab {
            id: "photos".into(),
            title: "照片".into(),
            icon: PluginImage {
                path: "/_wonton/api/images/photos.png".into(),
            },
            icon_selected: None,
            path: "/photos".into(),
            layout: TabLayout::EdgeToEdge,
        }],
        bot_user_id: None,
        default_bot_visibility: None,
        upgrade: Some(UpgradeOffer {
            version: "2.1.0".into(),
            release_notes: Some("支持视频转码".into()),
            permissions_changed: true,
        }),
        removable: true,
        notices: vec![],
        enabled_root_permissions: vec!["docker.socket".into()],
        install_progress: None,
        install_failure: None,
        tunnel_ports: Vec::new(),
        media_browse: None,
        matrix_widget: Some(PluginWidget {
            url: "/room?widgetId=$matrix_widget_id".into(),
            entry: WidgetEntry::VideoCall,
            capabilities: vec!["org.matrix.msc4157.send.delayed_event".into()],
        }),
    }
}
