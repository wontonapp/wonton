//! 测试共用的样本。

use std::str::FromStr;

use iroh::{RelayUrl, SecretKey};

use super::*;

pub(super) fn identity() -> PeerIdentity {
    PeerIdentity {
        server_name: "abc.wonton.internal".to_owned(),
        owner_user_id: "@alice:abc.wonton.internal".to_owned(),
        owner_display_name: "Alice".to_owned(),
        relays: vec!["https://relay.example.com./".to_owned()],
        addrs: vec!["192.168.1.20:18482".parse().unwrap()],
    }
}

pub(super) fn certificate() -> PeerCertificate {
    let key = rcgen::KeyPair::generate().unwrap();
    let params = rcgen::CertificateParams::new(vec!["abc.wonton.internal".to_owned()]).unwrap();
    PeerCertificate::from_der(params.self_signed(&key).unwrap().der().to_vec()).unwrap()
}

pub(super) fn code() -> PeerPairingCode {
    PeerPairingCode {
        server_id: SecretKey::generate().public(),
        relay_urls: vec![RelayUrl::from_str("https://relay.example.com/").unwrap()],
        server_name: "abc.wonton.internal".to_owned(),
        token: PeerPairToken::from_bytes([0xab; TOKEN_LEN]),
    }
}
