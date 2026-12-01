use super::super::{FriendStatus, FriendsError};
use super::common::{ALICE, BOB, accept, open};

#[test]
fn checking_a_candidate_reserves_nothing_and_reuses_removed_identity_names() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    let before = store.snapshot();
    let candidate = store.candidate_username(ALICE).unwrap();
    assert_eq!(store.snapshot(), before);
    assert!(
        matches!(store.accept_candidate(ALICE, None, 10, |_| true, || Ok(candidate.clone())),
        Err(FriendsError::UsernameTaken(name)) if name == candidate)
    );
    assert_eq!(store.snapshot(), before);
    let accepted = store
        .accept_candidate(ALICE, None, 10, |_| false, || Ok(candidate.clone()))
        .unwrap();
    assert_eq!(accepted.username, candidate);
    store.remove(ALICE, 1000).unwrap();
    drop(store);
    let reopened = open(&temp);
    assert_eq!(reopened.candidate_username(ALICE).unwrap(), candidate);
    let restored = reopened
        .accept_candidate(
            ALICE,
            None,
            20,
            |_| false,
            || panic!("a tombstone keeps its checked name"),
        )
        .unwrap();
    assert_eq!(restored.username, candidate);
    assert!(restored.access_generation > accepted.access_generation);
    assert!(reopened.candidate_username("invalid").is_err());
}

#[test]
fn identity_survives_rename_restart_removal_and_reacceptance() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    let original = accept(&store, ALICE, "friend-alice");
    store
        .update_display_name(ALICE, Some("Real Matrix name"))
        .unwrap();
    store.record_opened(ALICE, 50).unwrap();
    drop(store);

    let store = open(&temp);
    let renamed = store.get(ALICE).unwrap();
    assert_eq!(renamed.username, original.username);
    assert_eq!(renamed.display_name.as_deref(), Some("Real Matrix name"));
    assert_eq!(renamed.last_opened_share_at_ms, Some(50));
    let removed = store.remove(ALICE, 1000).unwrap();
    assert_eq!(removed.status, FriendStatus::Removed);
    assert!(store.get(ALICE).is_none());
    assert!(store.find_username(&original.username).is_none());
    assert!(store.list_active().is_empty());
    assert_eq!(store.list_including_removed(), vec![removed]);
    drop(store);

    let store = open(&temp);
    let restored = store
        .accept_candidate(
            ALICE,
            None,
            900,
            |_| false,
            || panic!("reacceptance must not generate another username"),
        )
        .unwrap();
    assert_eq!(restored.username, original.username);
    assert_eq!(restored.accepted_order, original.accepted_order);
    assert_eq!(restored.accepted_at_ms, original.accepted_at_ms);
    assert!(restored.access_generation > original.access_generation);
    assert_eq!(restored.last_opened_share_at_ms, Some(50));
    assert_eq!(restored.display_name, None);
    assert_eq!(store.find_username(&original.username), Some(restored));
}

#[test]
fn retained_names_cannot_cross_matrix_identities_even_after_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    accept(&store, ALICE, "friend-occupied");
    store.remove(ALICE, 1000).unwrap();
    drop(store);
    let store = open(&temp);
    let before = store.snapshot();
    assert!(matches!(
        store.accept_candidate(BOB, None, 20, |_| false, || Ok("friend-occupied".into())),
        Err(FriendsError::UsernameTaken(_))
    ));
    assert_eq!(store.snapshot(), before);
    let bob = accept(&store, BOB, "friend-bob");
    assert_ne!(bob.username, before.friends[0].username);
    assert_eq!(store.list_active(), vec![bob]);
    assert!(store.taken("friend-occupied"));
}

#[test]
fn caller_collision_check_is_required_for_new_and_existing_identities() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    for username in ["owner", "member", "bot", "matrix-existing"] {
        let before = store.snapshot();
        assert!(matches!(
            store.accept_candidate(
                ALICE,
                None,
                10,
                |name| name == username,
                || Ok(username.to_owned())
            ),
            Err(FriendsError::UsernameTaken(_))
        ));
        assert_eq!(store.snapshot(), before);
    }
    let alice = accept(&store, ALICE, "friend-alice");
    store.remove(ALICE, 1000).unwrap();
    let before = store.snapshot();
    assert!(matches!(
        store.accept(ALICE, None, 20, |name| name == alice.username),
        Err(FriendsError::UsernameTaken(_))
    ));
    assert_eq!(store.snapshot(), before);
}

#[test]
fn generated_names_are_valid_distinct_and_do_not_depend_on_display_names() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    let alice = store
        .accept(ALICE, Some("同一个名字"), 10, |_| false)
        .unwrap();
    let bob = store
        .accept(BOB, Some("同一个名字"), 10, |_| false)
        .unwrap();
    assert_ne!(alice.username, bob.username);
    for friend in [alice, bob] {
        crate::owner::check_username(&friend.username).unwrap();
        crate::owner::check_not_reserved(&friend.username).unwrap();
        assert_eq!(store.find_username(&friend.username), Some(friend));
    }
}
