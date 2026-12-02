//! 各子模块共用的夹具：一条可编辑的中继项、一份就绪的表、取地址，以及一台空闲的 HomeLink。

use super::super::{
    RelaySettingEntry, RelaySettingsPhase, RelaySettingsView, RelaySource, RelayState,
};

pub(super) fn entry(url: &str, tier: u8) -> RelaySettingEntry {
    RelaySettingEntry {
        url: url.into(),
        token: None,
        quic_port: None,
        tier,
        source: RelaySource::Signed,
        state: RelayState::Unknown,
        editable: true,
    }
}

pub(super) fn view(entries: Vec<RelaySettingEntry>) -> RelaySettingsView {
    RelaySettingsView {
        phase: Some(RelaySettingsPhase::Ready),
        entries,
        ..Default::default()
    }
}

pub(super) fn urls(view: &RelaySettingsView) -> Vec<&str> {
    view.entries
        .iter()
        .map(|entry| entry.url.as_str())
        .collect()
}

pub(super) async fn idle_home() -> (
    tempfile::TempDir,
    std::sync::Arc<super::super::super::HomeLink>,
) {
    let dir = tempfile::tempdir().unwrap();
    let storage = super::super::super::storage::Storage::open(dir.path(), dir.path()).unwrap();
    let (_method_tx, method_rx) =
        tokio::sync::watch::channel(wonton_protocol::PushMethod::default());
    let home = super::super::super::HomeLink::new(
        tokio::runtime::Handle::current(),
        wonton_tunnel::sharing::ProxyHub::bind().await.unwrap(),
        storage,
        super::super::super::Network::DirectOnly,
        None,
        method_rx,
    )
    .unwrap();
    (dir, home)
}
