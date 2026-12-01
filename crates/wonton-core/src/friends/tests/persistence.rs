use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::{Arc, Barrier};

use super::super::{Friends, FriendsError};
use super::common::{ALICE, BOB, accept, open};

#[test]
fn concurrent_accepted_friends_and_profile_updates_do_not_overwrite_one_another() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(open(&temp));
    let ready = Arc::new(Barrier::new(9));
    std::thread::scope(|scope| {
        for index in 0..8 {
            let store = Arc::clone(&store);
            let ready = Arc::clone(&ready);
            scope.spawn(move || {
                ready.wait();
                let id = format!("@person{index}:one.example.test");
                accept(&store, &id, &format!("friend-{index}"));
                store
                    .update_display_name(&id, Some(&format!("Person {index}")))
                    .unwrap();
            });
        }
        ready.wait();
    });
    assert_eq!(store.snapshot().revision, 16);
    assert_eq!(store.list_active().len(), 8);
    for index in 0..8 {
        let friend = store
            .get(&format!("@person{index}:one.example.test"))
            .unwrap();
        assert_eq!(friend.username, format!("friend-{index}"));
        assert_eq!(friend.display_name, Some(format!("Person {index}")));
    }
    assert_eq!(open(&temp).snapshot(), store.snapshot());
}

#[test]
fn failed_persistence_changes_neither_memory_nor_subscriber_state() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    accept(&store, ALICE, "friend-alice");
    let before = store.snapshot();
    let mut changes = store.subscribe();
    changes.borrow_and_update();
    let core = temp.path().join("core");
    let saved_core = temp.path().join("saved-core");
    fs::rename(&core, &saved_core).unwrap();
    fs::write(&core, b"blocks the parent directory").unwrap();
    assert!(store.remove(ALICE, 1000).is_err());
    assert!(store.update_display_name(ALICE, Some("Changed")).is_err());
    assert!(store.record_opened(ALICE, 100).is_err());
    assert!(store.accept(BOB, None, 20, |_| false).is_err());
    assert_eq!(store.snapshot(), before);
    assert!(!changes.has_changed().unwrap());
    fs::remove_file(&core).unwrap();
    fs::rename(saved_core, core).unwrap();
    assert_eq!(open(&temp).snapshot(), before);
}

#[test]
fn corrupt_json_and_invalid_records_are_rejected_without_overwriting() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    accept(&store, ALICE, "friend-alice");
    let valid = serde_json::to_value(store.snapshot().as_ref()).unwrap();
    drop(store);
    let path = temp.path().join("core/friends.json");
    let mut cases = vec![serde_json::json!({})];
    let mut invalid = valid.clone();
    invalid["friends"][0]["user_id"] = "not a Matrix ID".into();
    cases.push(invalid);
    let mut invalid = valid.clone();
    let duplicate = invalid["friends"][0].clone();
    invalid["friends"].as_array_mut().unwrap().push(duplicate);
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid["friends"][0]["accepted_order"] = 0.into();
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid["friends"][0]["access_generation"] = 0.into();
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid["friends"][0]["access_generation"] = 999999.into();
    cases.push(invalid);
    let mut invalid = valid;
    invalid["friends"][0]["username"] = "invalid/name".into();
    cases.push(invalid);
    for invalid in cases {
        let bytes = serde_json::to_vec(&invalid).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(
            Friends::open(&path),
            Err(FriendsError::Corrupt { .. })
        ));
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    fs::write(&path, b"{ interrupted").unwrap();
    assert!(matches!(
        Friends::open(&path),
        Err(FriendsError::Corrupt { .. })
    ));
    assert_eq!(fs::read(path).unwrap(), b"{ interrupted");
}

#[test]
fn failed_atomic_rename_leaves_no_staged_registry_and_publishes_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    accept(&store, ALICE, "friend-alice");
    let before = store.snapshot();
    let mut changes = store.subscribe();
    changes.borrow_and_update();
    let path = temp.path().join("core/friends.json");
    fs::rename(&path, temp.path().join("saved.json")).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(store.remove(ALICE, 1000).is_err());
    assert_eq!(store.snapshot(), before);
    assert!(!changes.has_changed().unwrap());
    let entries: Vec<_> = fs::read_dir(temp.path().join("core"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, vec![std::ffi::OsString::from("friends.json")]);
    fs::remove_dir(&path).unwrap();
    fs::rename(temp.path().join("saved.json"), &path).unwrap();
    assert_eq!(open(&temp).snapshot(), before);
}

#[test]
fn atomic_replacement_uses_a_private_inode_and_never_truncates_a_destination_symlink() {
    let temp = tempfile::tempdir().unwrap();
    let store = open(&temp);
    accept(&store, ALICE, "friend-alice");
    let path = temp.path().join("core/friends.json");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let old_bytes = fs::read(&path).unwrap();
    let old = fs::File::open(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
    store.update_display_name(ALICE, Some("Changed")).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    use std::io::Read;
    let mut still_old = Vec::new();
    (&old).read_to_end(&mut still_old).unwrap();
    assert_eq!(still_old, old_bytes);
    let target = temp.path().join("unrelated");
    fs::write(&target, b"not registry data").unwrap();
    fs::remove_file(&path).unwrap();
    symlink(&target, &path).unwrap();
    store
        .update_display_name(ALICE, Some("Changed again"))
        .unwrap();
    assert_eq!(fs::read(target).unwrap(), b"not registry data");
    assert!(
        !fs::symlink_metadata(&path)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(open(&temp).snapshot(), store.snapshot());
}
