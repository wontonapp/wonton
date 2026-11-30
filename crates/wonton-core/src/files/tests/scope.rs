use wonton_protocol::FileFailure;

use super::super::record::Accessor;
use super::super::test_support::{Fixture, share};
use super::common::{hermes, kind};
use crate::files::test_support::any_langs;

#[tokio::test]
async fn bots_and_devices_outside_the_scope_are_told_apart() {
    let f = Fixture::new();
    f.put("photos/a.jpg", b"photo");
    let record = f
        .files
        .register_share(&hermes(), share("photos/a.jpg"), None, None, &any_langs())
        .await
        .unwrap();
    assert_eq!(
        kind(
            f.files
                .authorize(&record.id, &Accessor::Owner, &any_langs())
                .await
        ),
        FileFailure::NotShared
    );
    assert_eq!(
        kind(
            f.files
                .authorize(&record.id, &Accessor::Bot("other".into()), &any_langs())
                .await
        ),
        FileFailure::FileUnknown
    );
    assert!(
        f.files
            .authorize(&record.id, &Accessor::Bot("hermes".into()), &any_langs())
            .await
            .is_ok()
    );

    let shared = f
        .files
        .share_with_owner(&record.id, "hermes", &any_langs())
        .await
        .unwrap();
    assert_eq!(shared.expires_at, None);
    assert_eq!(
        f.files
            .info(&record.id, &Accessor::Owner, &any_langs())
            .await
            .unwrap()
            .size,
        Some(5)
    );
    assert_eq!(
        kind(
            f.files
                .share_with_owner(&record.id, "other", &any_langs())
                .await
        ),
        FileFailure::FileUnknown,
        "不在范围里的 Bot 分享不了"
    );
}

#[tokio::test]
async fn an_expired_id_is_expired_for_its_bot_and_unknown_for_everyone_else() {
    let f = Fixture::new();
    f.put("photos/a.jpg", b"photo");
    let mut record = f
        .files
        .register_share(&hermes(), share("photos/a.jpg"), None, None, &any_langs())
        .await
        .unwrap();
    record.expires_at = Some(1);
    f.files.registry.save(record.clone()).unwrap();
    assert_eq!(
        kind(
            f.files
                .authorize(&record.id, &Accessor::Bot("hermes".into()), &any_langs())
                .await
        ),
        FileFailure::FileExpired
    );
    assert_eq!(
        kind(
            f.files
                .authorize(&record.id, &Accessor::Bot("other".into()), &any_langs())
                .await
        ),
        FileFailure::FileUnknown
    );
    assert_eq!(
        kind(
            f.files
                .authorize(&record.id, &Accessor::Owner, &any_langs())
                .await
        ),
        FileFailure::FileUnknown
    );
    let fresh = f
        .files
        .register_share(&hermes(), share("photos/a.jpg"), None, None, &any_langs())
        .await
        .unwrap();
    assert_ne!(fresh.id, record.id, "过期后再找一次就有新编号");
}
