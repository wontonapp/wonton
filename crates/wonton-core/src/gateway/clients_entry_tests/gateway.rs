//! 只给测试用的网关：主人身份、假 Docker 和假 Tunnel，不连任何中继。

use super::*;

pub(super) fn gateway(h: &Harness) -> Gateway {
    let profile = OwnerStore::for_test(&h.data_dir.join("clients-entry-owner"), &owner());
    // 不让测试连接任何中继，复用已有回环 endpoint。
    let tunnel = Tunnel::new(
        h.tunnel.devices.clone(),
        h.members.clone(),
        Arc::new(|| Languages::from_header(None)),
        h.tunnel.endpoint.clone(),
        0,
        Arc::new(crate::relay_settings::RelaySettings::for_table(
            RelayTable::from_relays(Vec::new()),
        )),
        tokio::sync::watch::channel(["192.0.2.10".parse().unwrap()].into()).1,
    );
    Gateway::new(
        crate::config::PublicUrls {
            scheme: "http".into(),
            base_domain: "core.homes.test".into(),
            port: 8080,
        },
        profile,
        "test-owner-token".into(),
        h.members.clone(),
        h.manager.clone(),
        None,
        HttpClient::new(),
        tunnel,
    )
    .with_public_access(true)
}
