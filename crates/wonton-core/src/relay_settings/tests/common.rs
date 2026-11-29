//! 共用的中继、启动输入和空 endpoint 夹具。

use super::*;
use std::path::Path;

pub(super) fn relay(url: &str, tier: u8) -> Relay {
    Relay {
        url: url.parse().unwrap(),
        token: None,
        quic_port: None,
        tier,
    }
}

pub(super) fn startup(builtin: Vec<Relay>, env: Option<&str>, file: Option<&Path>) -> Startup {
    Startup {
        builtin: RelayTable::from_relays(builtin),
        signed_url: None,
        signed_pubkey: None,
        env: env.map(|text| OwnerLayer::parse(text).unwrap()),
        file: file.map(Path::to_path_buf),
        proxy: None,
    }
}

#[cfg(test)]
pub(super) async fn empty_test_endpoint() -> iroh::Endpoint {
    use iroh::endpoint::presets;
    use iroh::{RelayMap, RelayMode};

    iroh::Endpoint::builder(presets::Minimal)
        .clear_ip_transports()
        .relay_mode(RelayMode::Custom(RelayMap::empty()))
        .bind_addr((std::net::Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .bind()
        .await
        .unwrap()
}
