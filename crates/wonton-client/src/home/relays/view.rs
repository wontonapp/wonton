//! 核心快照落到本机这份表上：整份替换，以及读失败时挂原因。

use wonton_protocol::{
    RelaySettingUpdate, RelaySettingsPhase, RelaySettingsSnapshot, RelaySettingsUpdate,
    RelaySettingsView,
};

pub(crate) fn apply_snapshot(view: &mut RelaySettingsView, snapshot: &RelaySettingsSnapshot) {
    view.phase = Some(RelaySettingsPhase::Ready);
    view.entries = snapshot.entries.clone();
    view.n0 = snapshot.n0;
    view.locked_by_env = snapshot.locked_by_env;
    view.warnings = snapshot.warnings.clone();
    view.dirty = false;
    view.load_problem = None;
    view.save_problem = None;
}

pub(crate) fn fail_load(view: &mut RelaySettingsView, reason: String) {
    view.phase = Some(RelaySettingsPhase::Failed {
        reason: Some(reason.clone()),
    });
    view.load_problem = Some(reason);
}

pub(crate) fn update_from(view: &RelaySettingsView) -> RelaySettingsUpdate {
    RelaySettingsUpdate {
        n0: view.n0,
        entries: view
            .entries
            .iter()
            .map(|entry| RelaySettingUpdate {
                url: entry.url.clone(),
                token: entry.token.clone(),
                quic_port: entry.quic_port,
                tier: entry.tier,
            })
            .collect(),
    }
}
