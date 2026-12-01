use std::str::FromStr;

use iroh::RelayUrl;
use url::Url;

use super::fixtures::code;
use super::*;

/// 契约：码经自己的 URI 往返，首尾空白不算数，版本是 1，不带直连地址。
#[test]
fn a_code_survives_its_own_uri() {
    let code = code();
    let uri = code.to_uri();
    assert!(uri.starts_with("wonton://peer?v=1&"), "{uri}");
    assert!(!uri.contains("addr="), "{uri}");
    assert_eq!(PeerPairingCode::parse(&uri).unwrap(), code);
    assert_eq!(PeerPairingCode::parse(&format!(" {uri}\n")).unwrap(), code);
}

/// 带尾点的中继地址解析成不带的：同一个中继在码里、表里、状态里只有一个写法（#200）。
#[test]
fn a_dotted_relay_url_parses_to_the_canonical_spelling() {
    let mut dotted = code();
    dotted.relay_urls[0] = RelayUrl::from_str("https://relay.example.com./").unwrap();
    let parsed = PeerPairingCode::parse(&dotted.to_uri()).unwrap();
    assert_eq!(
        parsed.relay_urls,
        vec![RelayUrl::from_str("https://relay.example.com/").unwrap()]
    );
    assert_eq!(parsed.server_name, dotted.server_name);
    assert_eq!(parsed.token, dotted.token);
}

/// 契约：别的二维码、旧版本和缺字段的码分得清。
#[test]
fn other_codes_and_broken_fields_are_told_apart() {
    for text in ["https://example.com/", "hello", "wonton://pair?v=0"] {
        assert_eq!(
            PeerPairingCode::parse(text),
            Err(InvalidPeerCode::NotPeerCode),
            "{text}"
        );
    }
    let older = code().to_uri().replace("v=1", "v=0");
    assert_eq!(
        PeerPairingCode::parse(&older),
        Err(InvalidPeerCode::UnsupportedVersion("0".to_owned()))
    );
    let uri = code().to_uri();
    let without = |param: &str| {
        let mut url = Url::parse(&uri).unwrap();
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(key, _)| !param.split(',').any(|p| p == key))
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        url.query_pairs_mut().clear().extend_pairs(pairs);
        url.to_string()
    };
    for broken in [
        without("relay"),
        without("token"),
        without("name"),
        uri.replace("token=abab", "token=ABAB"),
    ] {
        assert!(
            matches!(
                PeerPairingCode::parse(&broken),
                Err(InvalidPeerCode::Malformed { .. })
            ),
            "{broken}"
        );
    }
}
