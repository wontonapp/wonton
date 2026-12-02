//! 各行为子模块共用：插件、任务、预览、房间和运行夹具。

use super::*;

pub(super) fn plugin(id: &str, state: PluginState, bot: Option<&str>) -> InstalledPlugin {
    InstalledPlugin {
        bot_danger_can_toggle: false,
        bot_shared: false,
        bot_danger: false,
        chat: Some(PluginChat {
            form: Default::default(),
        }),
        id: id.into(),
        title: format!("标题 {id}"),
        subtitle: None,
        summary: String::new(),
        version: "1.0.0".into(),
        revision: "1.0.0".into(),
        kind: wonton_protocol::PluginKind::Agent,
        runtime: Default::default(),
        icon: None,
        trust: wonton_protocol::PluginTrust::Official,
        source: None,
        provider: None,
        via_index: None,
        written_by: None,
        status: state,
        web_url: None,
        link_url: None,
        cross_origin_isolated: false,
        declares_tools: false,
        tabs: Vec::new(),
        bot_user_id: bot.map(str::to_owned),
        default_bot_visibility: bot.map(|_| wonton_protocol::DefaultBotVisibility::Visible),
        upgrade: None,
        removable: true,
        notices: Vec::new(),
        enabled_root_permissions: Vec::new(),
        install_progress: None,
        install_failure: None,
        tunnel_ports: Vec::new(),
        media_browse: None,
        matrix_widget: None,
    }
}

pub(super) fn task(id: &str, state: PluginTaskState) -> PluginTask {
    PluginTask {
        id: id.into(),
        title: format!("标题 {id}"),
        icon: None,
        operation: PluginOperation::Install,
        state,
        install_progress: None,
        waiting_for_connection: false,
        added_tools: None,
        dependents: Vec::new(),
    }
}

pub(super) fn preview(id: &str, has_bot: bool) -> InstallPreview {
    InstallPreview {
        source: Some(format!("github:owner/{id}@v1.0.0")),
        commit: None,
        digest: "sha256:abc".into(),
        plan: "opaque-install-plan".into(),
        id: id.into(),
        title: format!("标题 {id}"),
        subtitle: None,
        summary: String::new(),
        license: None,
        license_url: None,
        version: "1.0.0".into(),
        kind: wonton_protocol::PluginKind::Agent,
        runtime: Default::default(),
        security_tier: None,
        remote: None,
        scope_choices: Vec::new(),
        has_bot,
        icon: None,
        trust: wonton_protocol::PluginTrust::Official,
        provider: None,
        via_index: None,
        written_by: None,
        author: None,
        permissions: Vec::new(),
        widget_capabilities: Vec::new(),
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
        blocked: None,
        blocked_category: None,
        missing_profile: None,
        devices: None,
        lan_webui: None,
        always_allowed: Vec::new(),
        audience: None,
        install_gate: wonton_protocol::Gate::Allow,
        install_providers: Vec::new(),
    }
}

pub(super) fn room(bot: &str) -> RoomRow {
    RoomRow {
        unread_mentions: 0,
        layout: ChatLayout::default(),
        call_active: false,
        room_id: format!("!{bot}:home"),
        name: bot.into(),
        is_direct: true,
        direct_user_id: Some(bot.into()),
        plugin: None,
        bot_chat: None,
        bot: None,
        is_encrypted: true,
        is_read_only: false,
        membership: RoomMembership::Joined,
        preview: None,
        side_chats: false,
        unread_count: 0,
    }
}

pub(super) fn installed(plugins: Vec<InstalledPlugin>) -> InstalledPlugins {
    InstalledPlugins {
        plugins,
        upgrade_check: None,
    }
}

pub(super) fn progress(stage: InstallStage) -> Option<InstallProgress> {
    Some(InstallProgress {
        stage,
        percent: Some(40),
    })
}

pub(super) fn run(
    plugins: Vec<InstalledPlugin>,
    tasks: &[PluginTask],
    previews: &[InstallPreview],
    rooms: &[RoomRow],
    settling: &mut HashMap<String, Instant>,
    now: Instant,
) -> Vec<BotInstallRow> {
    let previews = previews
        .iter()
        .map(|preview| (preview.id.clone(), preview.clone()))
        .collect();
    rows(
        Some(&installed(plugins)),
        tasks,
        &previews,
        rooms,
        settling,
        now,
    )
}

pub(super) fn failed_record() -> InstalledPlugin {
    let mut value = serde_json::to_value(plugin(
        "app.hermes",
        PluginState::Degraded {
            reason: "pull failed; cleanup failed".into(),
        },
        None,
    ))
    .unwrap();
    value["source"] = serde_json::json!("github:owner/hermes@v1.0.0");
    value["install_failure"] = serde_json::json!({
        "kind": "image_pull_failed",
        "message": "pull failed",
        "stage": "pulling_images",
        "failed_plugin_id": "app.hermes",
        "cleanup_errors": ["cleanup failed"]
    });
    serde_json::from_value(value).unwrap()
}
