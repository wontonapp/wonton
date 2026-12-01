use super::super::Snapshot;
use super::common::{ALICE, accept, open};

#[test]
fn a_new_friend_starts_with_the_default_invite_role() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    let alice = accept(&store, ALICE, "friend-alice");
    assert_eq!(alice.role_id, crate::roles::DEFAULT_INVITE_ROLE);
    drop(store);
    let reopened = open(&temp);
    assert_eq!(reopened.get(ALICE).unwrap().role_id, alice.role_id);
}

#[test]
fn acceptance_rejects_invalid_ids_and_reserved_or_invalid_plugin_names_without_change() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    for user_id in ["alice", "@alice", "alice:one.example.test", "@alice:"] {
        assert!(store.accept(user_id, None, 10, |_| false).is_err());
    }
    for username in ["root", "nobody", "conduit", "invalid/name", "UpperCase"] {
        assert!(
            store
                .accept_candidate(ALICE, None, 10, |_| false, || Ok(username.into()))
                .is_err()
        );
    }
    assert_eq!(*store.snapshot(), Snapshot::default());
    // Matrix identity validation must retain ecosystem IDs rather than imposing POSIX localparts.
    let foreign = "@a.b=legacy:one.example.test:8448";
    assert_eq!(accept(&store, foreign, "friend-legacy").user_id, foreign);
}

#[test]
fn removal_records_when_it_happened_and_reacceptance_clears_it() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    accept(&store, ALICE, "friend-alice");
    assert_eq!(store.get(ALICE).unwrap().removed_at_ms, None);

    let removed = store.remove(ALICE, 4321).unwrap();
    assert_eq!(removed.removed_at_ms, Some(4321));
    assert_eq!(store.list_including_removed()[0].removed_at_ms, Some(4321));

    let again = accept(&store, ALICE, "friend-alice");
    assert_eq!(again.removed_at_ms, None);
}
