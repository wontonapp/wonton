use std::sync::Arc;

use super::super::FriendStatus;
use super::common::{ALICE, accept, open};

#[tokio::test]
async fn deletion_publishes_complete_effective_membership_without_lag_loss() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    let mut changes = store.subscribe();
    assert_eq!(changes.borrow_and_update().revision, 0);
    accept(&store, ALICE, "friend-alice");
    changes.changed().await.unwrap();
    let listed = Arc::clone(&changes.borrow_and_update());
    assert!(listed.get(ALICE).is_some());

    // Coalesce more mutations than an ordinary bounded event queue can retain.
    for index in 0..100 {
        store
            .update_display_name(ALICE, Some(&format!("Name {index}")))
            .unwrap();
    }
    changes.changed().await.unwrap();
    let renamed = Arc::clone(&changes.borrow_and_update());
    assert_eq!(
        renamed.get(ALICE).unwrap().display_name.as_deref(),
        Some("Name 99")
    );
    assert!(renamed.revision > listed.revision);
    store.remove(ALICE, 1000).unwrap();
    changes.changed().await.unwrap();
    let deleted = Arc::clone(&changes.borrow_and_update());
    assert!(deleted.get(ALICE).is_none());
    assert!(deleted.active().next().is_none());
    assert!(deleted.revision > renamed.revision);
    assert_eq!(deleted.friends[0].status, FriendStatus::Removed);
    assert!(listed.get(ALICE).is_some()); // Existing immutable snapshots are not mutated.
}

#[test]
fn subscribing_before_first_check_observes_an_intervening_deletion() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    accept(&store, ALICE, "friend-alice");
    let mut changes = store.subscribe();
    assert!(changes.borrow_and_update().get(ALICE).is_some());
    store.remove(ALICE, 1000).unwrap();
    assert!(changes.has_changed().unwrap());
    assert!(changes.borrow_and_update().get(ALICE).is_none());
}

#[test]
fn invalid_changes_and_inactive_friend_updates_leave_everything_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    accept(&store, ALICE, "friend-alice");
    let mut changes = store.subscribe();
    changes.borrow_and_update();
    let before = store.snapshot();
    assert!(
        store
            .update_display_name(ALICE, Some("invalid\nname"))
            .is_err()
    );
    assert_eq!(store.snapshot(), before);
    assert!(!changes.has_changed().unwrap());
    store.remove(ALICE, 1000).unwrap();
    let removed = store.snapshot();
    assert!(store.update_display_name(ALICE, Some("New")).is_err());
    assert!(store.record_opened(ALICE, 20).is_err());
    assert!(store.set_role(ALICE, "friend").is_err());
    assert_eq!(store.snapshot(), removed);
}

#[tokio::test]
async fn coalesced_remove_and_reaccept_invalidates_old_grants_and_connection_generations() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    let original = accept(&store, ALICE, "friend-alice");
    assert_eq!(original.access_generation, store.snapshot().revision);
    let duplicate = store.accept(ALICE, Some("Renamed"), 20, |_| false).unwrap();
    assert_eq!(duplicate.access_generation, original.access_generation);
    let mut changes = store.subscribe();
    let authenticated_generation = changes
        .borrow_and_update()
        .get(ALICE)
        .unwrap()
        .access_generation;
    store.remove(ALICE, 1000).unwrap();
    let restored = store.accept(ALICE, None, 30, |_| false).unwrap();
    changes.changed().await.unwrap();
    let latest = Arc::clone(&changes.borrow_and_update());
    let active = latest.get(ALICE).unwrap();
    assert_eq!(active.username, original.username);
    assert_ne!(active.access_generation, authenticated_generation);
    assert_eq!(active.access_generation, latest.revision);
    assert_eq!(restored.access_generation, active.access_generation);
    assert!(!changes.has_changed().unwrap());
    drop(store);
    let reopened = open(&temp);
    assert_eq!(
        reopened.get(ALICE).unwrap().access_generation,
        restored.access_generation
    );
    reopened.remove(ALICE, 1000).unwrap();
    let restored_again = reopened.accept(ALICE, None, 40, |_| false).unwrap();
    assert!(restored_again.access_generation > restored.access_generation);
}
