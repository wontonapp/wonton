use std::fs;

use wonton_protocol::{OwnerProfile, OwnerProfileUpdate};

use super::record::RECORD;
use super::*;

#[test]
fn the_first_start_records_the_name_and_later_starts_must_match_it() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("core");
    assert_eq!(lock_username(&state, Some("alice")).unwrap(), "alice");
    assert_eq!(lock_username(&state, Some("alice")).unwrap(), "alice");
    // 没配不算冲突：`.env` 丢了也起得来，还是原来的人。
    assert_eq!(lock_username(&state, None).unwrap(), "alice");
    let error = lock_username(&state, Some("bob")).unwrap_err().to_string();
    for needed in ["bob", "alice", "owner.json", "重新安装"] {
        assert!(error.contains(needed), "{error}");
    }
    assert_eq!(lock_username(&state, None).unwrap(), "alice", "记录没被改");
}

#[test]
fn without_a_setting_the_name_is_owner_and_it_is_recorded() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(lock_username(dir.path(), None).unwrap(), "owner");
    assert!(lock_username(dir.path(), Some("alice")).is_err());
}

#[test]
fn a_damaged_record_stops_the_start_and_is_not_overwritten() {
    for text in ["", "{", r#"{"username":"Bad/Name"}"#] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(RECORD);
        fs::write(&path, text).unwrap();
        let error = lock_username(dir.path(), Some("alice")).unwrap_err();
        assert!(matches!(error, LockError::Unreadable { .. }), "{text}");
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}

fn filled_in(store: &OwnerStore, name: &str, email: &str) -> Result<OwnerProfile, ProfileError> {
    store.update(&OwnerProfileUpdate {
        display_name: name.to_owned(),
        email: Some(email.to_owned()),
    })
}

#[test]
fn a_new_identity_has_only_the_username_and_filling_it_in_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    lock_username(dir.path(), Some("alice")).unwrap();
    let store = OwnerStore::open(dir.path()).unwrap();
    assert_eq!(store.profile().display_name, None);
    assert_eq!(store.owner().display_name, "alice");
    assert_eq!(store.owner().email, None);

    let saved = filled_in(&store, "  爱丽丝 ", " alice@example.com ").unwrap();
    assert_eq!(saved.display_name.as_deref(), Some("爱丽丝"));
    assert_eq!(saved.email.as_deref(), Some("alice@example.com"));

    lock_username(dir.path(), Some("alice")).unwrap();
    let reopened = OwnerStore::open(dir.path()).unwrap();
    assert_eq!(reopened.owner().display_name, "爱丽丝");
    assert_eq!(reopened.email().as_deref(), Some("alice@example.com"));
    assert_eq!(reopened.username(), "alice");
}

#[test]
fn a_bad_update_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    lock_username(dir.path(), None).unwrap();
    let store = OwnerStore::open(dir.path()).unwrap();
    filled_in(&store, "你", "me@example.com").unwrap();
    let too_long = "字".repeat(65);
    for (name, email) in [
        ("", "new@example.com"),
        ("  ", "new@example.com"),
        (too_long.as_str(), "new@example.com"),
        ("a\nb", "new@example.com"),
        ("新", "not-an-email"),
    ] {
        assert!(matches!(
            filled_in(&store, name, email),
            Err(ProfileError::Invalid(_))
        ));
    }
    assert_eq!(store.owner().display_name, "你");
    assert_eq!(store.email().as_deref(), Some("me@example.com"));
}

#[test]
fn the_email_is_optional_until_it_is_filled_in() {
    let dir = tempfile::tempdir().unwrap();
    lock_username(dir.path(), None).unwrap();
    let store = OwnerStore::open(dir.path()).unwrap();
    let saved = filled_in(&store, "你", "  ").unwrap();
    assert_eq!(saved.display_name.as_deref(), Some("你"));
    assert_eq!(saved.email, None);

    filled_in(&store, "你", "me@example.com").unwrap();
    assert!(matches!(
        filled_in(&store, "你", ""),
        Err(ProfileError::Invalid(_))
    ));
    assert_eq!(store.email().as_deref(), Some("me@example.com"));
}

#[test]
fn a_record_with_a_bad_email_stops_the_start() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(RECORD),
        r#"{"username":"owner","display_name":null,"email":"not-an-email"}"#,
    )
    .unwrap();
    assert!(matches!(
        lock_username(dir.path(), None),
        Err(LockError::Unreadable { .. })
    ));
}

#[test]
fn checking_before_install_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    check_before_install(dir.path(), Some("alice")).unwrap();
    assert!(!dir.path().join(RECORD).exists());
}

#[test]
fn reserved_names_are_refused_only_when_first_recorded() {
    for reserved in ["root", "guest", "nogroup", "wonton-core", "conduit"] {
        let dir = tempfile::tempdir().unwrap();
        for error in [
            lock_username(dir.path(), Some(reserved)).unwrap_err(),
            check_before_install(dir.path(), Some(reserved)).unwrap_err(),
        ] {
            assert!(matches!(error, LockError::Reserved(_)), "{reserved}");
        }
        assert!(!dir.path().join(RECORD).exists());

        // 名字是后来才进名单的：已有的主机照常起来。
        fs::write(
            dir.path().join(RECORD),
            format!(r#"{{"username":"{reserved}"}}"#),
        )
        .unwrap();
        assert_eq!(lock_username(dir.path(), Some(reserved)).unwrap(), reserved);
        assert_eq!(lock_username(dir.path(), None).unwrap(), reserved);
        check_before_install(dir.path(), Some(reserved)).unwrap();
    }
}

#[test]
fn usernames_are_portable() {
    for good in ["owner", "alice", "a", "al_ice-1", &"a".repeat(32)] {
        assert_eq!(check_username(good), Ok(()), "{good}");
    }
    let too_long = "a".repeat(33);
    for bad in [
        "", "Alice", "a/b", "a+b", "a=b", "a.b", "a b", "1a", "_a", "-a", "张三", &too_long,
    ] {
        assert!(check_username(bad).is_err(), "{bad}");
    }
}

#[test]
fn only_iana_time_zone_names_are_accepted() {
    for good in ["UTC", "Asia/Shanghai", "America/New_York", "Etc/UTC"] {
        assert_eq!(check_time_zone(good), Ok(()), "{good}");
    }
    for bad in ["", "CST-8", ":/etc/localtime", "asia/shanghai", "Mars/Base"] {
        assert!(check_time_zone(bad).is_err(), "{bad}");
    }
}
