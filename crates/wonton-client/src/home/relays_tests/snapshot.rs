//! 快照：应用核心给的一份时清掉脏标记和问题，交给核心的更新带着整张表。

use super::super::*;
use super::common::{entry, urls, view};

#[test]
fn applying_a_snapshot_clears_dirty_and_problems() {
    let mut view = RelaySettingsView {
        dirty: true,
        load_problem: Some("load".into()),
        save_problem: Some("save".into()),
        ..Default::default()
    };
    let snapshot = RelaySettingsSnapshot {
        entries: vec![entry("https://relay.example.org/", 0)],
        n0: true,
        locked_by_env: true,
        warnings: vec!["warning".into()],
    };
    apply_snapshot(&mut view, &snapshot);
    assert_eq!(view.phase, Some(RelaySettingsPhase::Ready));
    assert_eq!(urls(&view), ["https://relay.example.org/"]);
    assert!(view.n0);
    assert!(view.locked_by_env);
    assert_eq!(view.warnings, ["warning"]);
    assert!(!view.dirty);
    assert!(view.load_problem.is_none());
    assert!(view.save_problem.is_none());
}

#[test]
fn update_from_carries_the_whole_table() {
    let mut view = view(vec![entry("https://relay.example.org/", 0)]);
    view.entries[0].token = Some(SecretString::new("secret"));
    view.n0 = true;
    let update = update_from(&view);
    assert!(update.n0);
    assert_eq!(update.entries.len(), 1);
    assert_eq!(update.entries[0].url, "https://relay.example.org/");
    assert_eq!(
        update.entries[0].token.as_ref().map(SecretString::expose),
        Some("secret")
    );
    assert_eq!(update.entries[0].tier, 0);
}
