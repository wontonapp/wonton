//! 码本身：版本升到 1、不含直连地址，中继地址拼进连出码方的地址。

use std::sync::Arc;

use wonton_tunnel::peer_pair::{PeerPairToken, PeerPairingCode};

use super::common::Issuer;
use super::servers::{code_for, start};

/// 码的契约：版本升到 1，只有 endpoint ID、中继、服务器名和令牌，没有直连地址。
#[tokio::test]
async fn the_code_speaks_version_one_and_carries_no_direct_address() {
    let issuer_state = Arc::new(Issuer::new());
    let issuer = start(issuer_state.clone()).await;
    let code = code_for(&issuer, issuer_state.token.clone());
    let uri = code.to_uri();
    assert!(uri.starts_with("wonton://peer?v=1&"), "{uri}");
    assert!(uri.contains("token="), "{uri}");
    assert!(!uri.contains("addr="), "{uri}");
    assert_eq!(PeerPairingCode::parse(&uri).unwrap(), code);
    assert_eq!(
        PeerPairingCode::parse(&uri.replace("v=1", "v=0")),
        Err(wonton_tunnel::peer_pair::InvalidPeerCode::UnsupportedVersion("0".to_owned()))
    );
    issuer.server.shutdown().await;
}

/// 码里的中继地址拼进连出码方的地址；没有直连地址。
#[tokio::test]
async fn the_code_address_holds_the_relay_only() {
    let issuer = start(Arc::new(Issuer::new())).await;
    let code = code_for(&issuer, PeerPairToken::from_bytes([7; 16]));
    let addr = code.server_addr();
    assert_eq!(addr.id, issuer.id);
    assert_eq!(
        addr.relay_urls().collect::<Vec<_>>(),
        vec![&"https://relay.example.com/".parse().unwrap()]
    );
    assert_eq!(addr.ip_addrs().count(), 0);
    issuer.server.shutdown().await;
}
