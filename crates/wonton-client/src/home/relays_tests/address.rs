//! 地址的校验和归一化：去空白、补尾斜杠、去 DNS 根点、拒坏地址和重复，端口从片段里取。

use super::super::*;
use super::common::{entry, urls, view};

#[test]
fn add_normalizes_the_address_and_trims_a_blank_token() {
    let mut view = view(Vec::new());
    add(
        &mut view,
        "  https://relay.example.org  ".into(),
        Some(SecretString::new("  ")),
        Some(7842),
        Some(3),
    )
    .unwrap();
    assert_eq!(view.entries[0].url, "https://relay.example.org/");
    assert!(view.entries[0].token.is_none());
    assert_eq!(view.entries[0].quic_port, Some(7842));
    assert_eq!(view.entries[0].tier, 3);
}

#[test]
fn add_rejects_bad_addresses_and_duplicates() {
    let mut view = view(vec![entry("https://relay.example.org/", 0)]);
    for url in [
        "http://relay.example.org",
        "not a url",
        "https://token@relay.example.org",
    ] {
        assert!(
            matches!(
                add(&mut view, url.into(), None, None, None),
                Err(CoreError::InvalidInput { .. })
            ),
            "{url}"
        );
    }
    assert!(matches!(
        add(
            &mut view,
            "https://relay.example.org".into(),
            None,
            None,
            None
        ),
        Err(CoreError::InvalidInput { .. })
    ));
}

#[test]
fn addresses_drop_the_dns_root_dot() {
    let mut view = view(Vec::new());
    add(
        &mut view,
        "https://Relay.Example.org.".into(),
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(urls(&view), ["https://relay.example.org/"]);
    // 带根点的写法和不带的算同一条。
    assert!(matches!(
        add(
            &mut view,
            "https://relay.example.org".into(),
            None,
            None,
            None
        ),
        Err(CoreError::InvalidInput { .. })
    ));
}

#[test]
fn add_takes_the_quic_port_from_the_fragment() {
    let mut view = view(Vec::new());
    add(
        &mut view,
        "https://relay.example.org.#7843".into(),
        None,
        None,
        Some(0),
    )
    .unwrap();
    assert_eq!(view.entries[0].url, "https://relay.example.org/");
    assert_eq!(view.entries[0].quic_port, Some(7843));
}

#[test]
fn an_explicit_port_wins_over_the_fragment() {
    let mut view = view(Vec::new());
    add(
        &mut view,
        "https://relay.example.org#7843".into(),
        None,
        Some(9000),
        Some(0),
    )
    .unwrap();
    assert_eq!(view.entries[0].quic_port, Some(9000));
}
