//! 加、改、删：默认落最后一档、令牌空串清掉、改档位重排、删不存在的报错、子路径也能改删。

use super::super::*;
use super::common::{entry, urls, view};

#[test]
fn add_appends_at_the_last_tier_by_default() {
    let mut view = view(vec![entry("https://first.example.org/", 0)]);
    add(
        &mut view,
        "https://second.example.org".into(),
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        urls(&view),
        ["https://first.example.org/", "https://second.example.org/"]
    );
    assert!(view.entries[1].editable);
    assert_eq!(view.entries[1].source, RelaySource::Settings);
}

#[test]
fn update_keeps_the_token_when_none_and_clears_it_on_an_empty_string() {
    let mut view = view(vec![entry("https://relay.example.org/", 0)]);
    view.entries[0].token = Some(SecretString::new("secret"));

    update(
        &mut view,
        "https://relay.example.org".into(),
        None,
        Some(9000),
        Some(1),
    )
    .unwrap();
    assert_eq!(
        view.entries[0].token.as_ref().map(SecretString::expose),
        Some("secret")
    );
    assert_eq!(view.entries[0].quic_port, Some(9000));
    assert_eq!(view.entries[0].tier, 1);

    update(
        &mut view,
        "https://relay.example.org".into(),
        Some(SecretString::new("")),
        None,
        None,
    )
    .unwrap();
    assert!(view.entries[0].token.is_none());
    // 端口空着表示清掉，档位空着表示不动。
    assert_eq!(view.entries[0].quic_port, None);
    assert_eq!(view.entries[0].tier, 1);
}

#[test]
fn update_resorts_by_tier() {
    let mut view = view(vec![
        entry("https://first.example.org/", 0),
        entry("https://second.example.org/", 1),
    ]);
    update(
        &mut view,
        "https://first.example.org".into(),
        None,
        None,
        Some(2),
    )
    .unwrap();
    assert_eq!(
        urls(&view),
        ["https://second.example.org/", "https://first.example.org/"]
    );
}

#[test]
fn remove_reports_a_missing_entry() {
    let mut view = view(vec![entry("https://relay.example.org/", 0)]);
    remove(&mut view, "https://relay.example.org".into()).unwrap();
    assert!(view.entries.is_empty());
    assert!(matches!(
        remove(&mut view, "https://relay.example.org".into()),
        Err(CoreError::InvalidInput { .. })
    ));
}

#[test]
fn a_subpath_snapshot_without_a_trailing_slash_can_be_updated_and_removed() {
    let mut view = view(vec![
        entry("https://relay.example.org/relay", 0),
        entry("https://other.example.org/", 1),
    ]);
    update(
        &mut view,
        "https://relay.example.org/relay".into(),
        None,
        None,
        Some(2),
    )
    .unwrap();
    assert_eq!(view.entries[1].tier, 2);
    remove(&mut view, "https://relay.example.org/relay".into()).unwrap();
    assert_eq!(urls(&view), ["https://other.example.org/"]);
}
