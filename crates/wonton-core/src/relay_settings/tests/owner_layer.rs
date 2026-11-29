//! `WONTON_RELAYS` 的解析：`no-n0`、`n0`、删除标记和空值。

use super::*;

#[test]
fn no_n0_and_removal_markers_parse() {
    let layer = OwnerLayer::parse("https://a.example,!https://b.example,no-n0").unwrap();
    assert!(!layer.n0);
    assert_eq!(layer.relays.remove().len(), 1);
    let layer = OwnerLayer::parse("n0").unwrap();
    assert!(layer.n0);
    assert!(layer.relays.tier(0).iter().any(|relay| is_n0(&relay.url)));
}

#[test]
fn a_blank_owner_value_is_a_config_error() {
    assert!(OwnerLayer::parse("  ").is_err());
}

fn is_n0(url: &RelayUrl) -> bool {
    wonton_tunnel::relays::is_public_relay(url)
}
