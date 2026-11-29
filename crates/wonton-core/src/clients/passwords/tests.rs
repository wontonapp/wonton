//! 口令存储的行为测试。

use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::rules::TOKEN_ALPHABET;

use super::*;

#[test]
fn stored_0600() {
    let dir = tempfile::tempdir().unwrap();
    let store = PasswordStore::open(dir.path()).unwrap();
    let created = store
        .create("app.demo", "phone", Some(("device-a", Some("iPad"))))
        .unwrap();
    assert_eq!(created.value.len(), 26);
    assert!(
        created
            .value
            .bytes()
            .all(|byte| TOKEN_ALPHABET.contains(&byte))
    );
    assert_eq!(
        fs::metadata(dir.path().join(FILE_NAME))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}

#[test]
fn revocation_invalidates_authentication_and_stream_guard() {
    let dir = tempfile::tempdir().unwrap();
    let store = PasswordStore::open(dir.path()).unwrap();
    let created = store.create("app.demo", "phone", None).unwrap();
    let receiver = store
        .authenticate("app.demo", &created.value)
        .unwrap()
        .unwrap();
    store.revoke("app.demo", "pw-1").unwrap();
    assert!(*receiver.borrow());
    assert!(
        store
            .authenticate("app.demo", &created.value)
            .unwrap()
            .is_none()
    );
}

#[test]
fn pending_value_stays_usable_until_finished() {
    let dir = tempfile::tempdir().unwrap();
    let store = PasswordStore::open(dir.path()).unwrap();
    let created = store.create("app.demo", "phone", None).unwrap();
    store
        .begin_rotate("app.demo", &created.id, Some("next".into()))
        .unwrap();
    assert_eq!(
        store.snapshot("app.demo", &created.id).unwrap().state,
        State::PendingRotate {
            next: Some("next".into())
        }
    );
    assert!(
        store
            .authenticate("app.demo", &created.value)
            .unwrap()
            .is_some()
    );
    store
        .finish_rotate("app.demo", &created.id, None, false)
        .unwrap();
    assert_eq!(
        store.snapshot("app.demo", &created.id).unwrap().value,
        "next"
    );
}

#[test]
fn legacy_pending_reads_as_pending_revoke() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        r#"{"plugins":{"app.demo":[{"id":"pw-1","label":"phone","value":"v","pending":true}]}}"#,
    )
    .unwrap();
    let store = PasswordStore::open(dir.path()).unwrap();
    assert_eq!(
        store.snapshot("app.demo", "pw-1").unwrap().state,
        State::PendingRevoke
    );
    // 迁移在内存里完成；下一次落盘（取值会记 viewed_by）写出去才不带旧键。
    store.read("app.demo", "pw-1", None).unwrap();
    let reopened = PasswordStore::open(dir.path()).unwrap();
    assert!(
        !fs::read_to_string(dir.path().join(FILE_NAME))
            .unwrap()
            .contains("\"pending\"")
    );
    assert_eq!(
        reopened.snapshot("app.demo", "pw-1").unwrap().state,
        State::PendingRevoke
    );
}

#[test]
fn issue_flag_survives_reopen_and_plugin_removal_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = PasswordStore::open(dir.path()).unwrap();
    assert!(!store.issued("app.demo"));
    store.mark_issued("app.demo").unwrap();
    assert!(PasswordStore::open(dir.path()).unwrap().issued("app.demo"));
    store.remove_plugin("app.demo").unwrap();
    assert!(!PasswordStore::open(dir.path()).unwrap().issued("app.demo"));
}
