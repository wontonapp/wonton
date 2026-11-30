use wonton_protocol::{FileFailure, FileSource};

use super::super::BotRef;
use super::super::test_support::{Fixture, share};
use super::common::{hermes, kind};
use crate::files::test_support::any_langs;

#[tokio::test]
async fn a_bot_gets_the_same_id_for_the_same_reference() {
    let f = Fixture::new();
    f.put("photos/a.jpg", b"photo");
    let first = f
        .files
        .register_share(
            &hermes(),
            share("photos/a.jpg"),
            None,
            Some("image/jpeg"),
            &any_langs(),
        )
        .await
        .unwrap();
    assert_eq!(first.name, "a.jpg");
    assert_eq!(
        first.source,
        FileSource::Bot {
            name: "hermes".into(),
            plugin: "app.files".into()
        }
    );
    assert!(first.expires_at.is_some());
    let again = f
        .files
        .register_share(&hermes(), share("photos/a.jpg"), None, None, &any_langs())
        .await
        .unwrap();
    assert_eq!(again.id, first.id);

    let other = BotRef {
        name: "other".into(),
        ..hermes()
    };
    let theirs = f
        .files
        .register_share(&other, share("photos/a.jpg"), None, None, &any_langs())
        .await
        .unwrap();
    assert_ne!(theirs.id, first.id);
}

#[tokio::test]
async fn registering_refuses_the_core_s_private_names() {
    let f = Fixture::new();
    f.put("transfers/.wonton-upload-abc", b"half");
    f.put("transfers/.WONTON-trash/3/a.pdf", b"secret");
    for path in [
        "transfers/.wonton-upload-abc",
        "transfers/.WONTON-trash/3/a.pdf",
    ] {
        assert_eq!(
            kind(
                f.files
                    .register_share(&hermes(), share(path), None, None, &any_langs())
                    .await
            ),
            FileFailure::PermissionDenied,
            "{path}"
        );
    }
}

#[tokio::test]
async fn registering_refuses_what_the_bot_should_not_reach() {
    let f = Fixture::new();
    f.put("photos/a.jpg", b"photo");
    std::os::unix::fs::symlink("/etc/passwd", f.shares_dir.join("photos/link")).unwrap();
    assert_eq!(
        kind(
            f.files
                .register_share(&hermes(), share("photos/link"), None, None, &any_langs())
                .await
        ),
        FileFailure::PermissionDenied
    );
    assert_eq!(
        kind(
            f.files
                .register_share(&hermes(), share("photos/missing"), None, None, &any_langs())
                .await
        ),
        FileFailure::FileGone
    );
}

#[tokio::test]
async fn concurrent_registrations_of_one_reference_get_one_id() {
    let f = Fixture::new();
    f.put("photos/a.jpg", b"photo");
    let register = || {
        let files = f.files.clone();
        tokio::spawn(async move {
            files
                .register_share(&hermes(), share("photos/a.jpg"), None, None, &any_langs())
                .await
                .unwrap()
                .id
        })
    };
    let tasks: Vec<_> = (0..8).map(|_| register()).collect();
    let mut ids = Vec::new();
    for task in tasks {
        ids.push(task.await.unwrap());
    }
    ids.dedup();
    assert_eq!(ids.len(), 1, "{ids:?}");
}
