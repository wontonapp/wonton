use std::time::Duration;

use wonton_protocol::FileFailure;

use super::super::record::{Accessor, Lookup, Origin};
use super::super::share_fs::ShareRef;
use super::super::test_support::Fixture;
use super::common::kind;
use crate::files::test_support::any_langs;
use crate::plugin::manager::now_secs;

#[tokio::test]
async fn deleting_only_touches_uploaded_files() {
    let f = Fixture::new();
    let id = f.shared_with_owner("photos/a.jpg", b"photo");
    f.files
        .delete(&id, "phone".to_owned(), &any_langs())
        .await
        .unwrap();
    assert!(f.shares_dir.join("photos/a.jpg").exists(), "原文件不动");
    assert_eq!(
        kind(f.files.authorize(&id, &Accessor::Owner, &any_langs()).await),
        FileFailure::FileUnknown
    );

    let id = f.uploaded("b.txt", b"mine");
    f.files
        .delete(&id, "phone".to_owned(), &any_langs())
        .await
        .unwrap();
    assert!(!f.home_dir().join("transfers/b.txt").exists());

    let id = f.uploaded("c.txt", b"mine");
    let path = f.home_dir().join("transfers/c.txt");
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, b"replaced by the owner").unwrap();
    assert_eq!(
        kind(f.files.delete(&id, "phone".to_owned(), &any_langs()).await),
        FileFailure::FileChanged
    );
    assert!(path.exists(), "已经是主人别的文件了");
    assert_eq!(
        kind(f.files.authorize(&id, &Accessor::Owner, &any_langs()).await),
        FileFailure::FileUnknown,
        "编号照删"
    );

    let id = f.uploaded("d.txt", b"mine");
    std::fs::remove_file(f.home_dir().join("transfers/d.txt")).unwrap();
    f.files
        .delete(&id, "phone".to_owned(), &any_langs())
        .await
        .unwrap();
}

/// 删除的请求断了：文件照样删完，审计照样写。
#[tokio::test]
async fn a_delete_whose_request_went_away_still_finishes_and_is_audited() {
    let f = Fixture::new();
    let id = f.uploaded("a.txt", b"mine");
    let langs = any_langs();
    let deleting = f.files.delete(&id, "phone".to_owned(), &langs);
    let _ = tokio::time::timeout(Duration::ZERO, deleting).await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while !f
            .audit_lines()
            .iter()
            .any(|line| line["event"] == "file_delete")
        {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("请求断了也要写审计");
    assert!(!f.home_dir().join("transfers/a.txt").exists());
    assert_eq!(
        kind(f.files.authorize(&id, &Accessor::Owner, &any_langs()).await),
        FileFailure::FileUnknown
    );
}

/// 文件删了，目录没能确认落盘：记录照删，审计写明。
#[tokio::test]
async fn a_delete_that_is_not_confirmed_on_disk_says_so_in_the_audit() {
    let f = Fixture::new();
    let id = f.uploaded("a.txt", b"mine");
    super::share_fs::tests::DIR_SYNC_FAILS.set(Some("a.txt".to_owned()));
    let record = f
        .files
        .authorize(&id, &Accessor::Owner, &any_langs())
        .await
        .unwrap();
    let outcome = f.files.delete_record_now(&record, &any_langs());
    super::share_fs::tests::DIR_SYNC_FAILS.set(None);
    assert_eq!(outcome.unwrap(), super::DELETED_UNSYNCED);
    assert!(!f.home_dir().join("transfers/a.txt").exists());
    assert_eq!(
        kind(f.files.authorize(&id, &Accessor::Owner, &any_langs()).await),
        FileFailure::FileUnknown
    );
}

/// 文件还在、删不掉：记录要留着，否则这个文件就再也没人管了。
#[tokio::test]
async fn a_delete_that_fails_keeps_the_record() {
    let f = Fixture::new();
    let elsewhere = f.put("elsewhere/a.txt", b"content");
    // 路径上的 `sub` 换成了软链接：打开时一定被拒绝，以 root 运行也一样。`transfers` 本身没事，别的步骤都走得通。
    let transfers = f.home_dir().join(super::TRANSFERS);
    std::fs::create_dir_all(&transfers).unwrap();
    std::os::unix::fs::symlink(elsewhere.parent().unwrap(), transfers.join("sub")).unwrap();
    let origin = Origin::Upload {
        reference: ShareRef {
            share: super::TRANSFERS.to_owned(),
            path: vec!["sub".to_owned(), "a.txt".to_owned()],
        },
        placed: super::share_fs::Snapshot {
            inode: 1,
            size: 7,
            modified_ns: 0,
        },
        username: "owner".into(),
    };
    let id = f.save("a.txt", origin, [Accessor::Owner].into());
    assert_eq!(
        kind(f.files.delete(&id, "phone".to_owned(), &any_langs()).await),
        FileFailure::PermissionDenied
    );
    assert!(matches!(
        f.files.registry.get(&id, now_secs()),
        Lookup::Found(_)
    ));
    assert!(elsewhere.exists());
}

#[tokio::test]
async fn a_restart_finds_the_file_a_crashed_delete_left_hidden() {
    let f = Fixture::new();
    let id = f.uploaded("a.txt", b"content");
    let transfers = f.home_dir().join(super::TRANSFERS);
    // 崩溃在改名之后。
    let hidden = transfers.join(".wonton-trash/0/a.txt");
    std::fs::rename(transfers.join("a.txt"), &hidden).unwrap();

    let reopened = f.reopen();
    assert!(!hidden.exists());
    assert_eq!(std::fs::read(transfers.join("a.txt")).unwrap(), b"content");
    assert!(
        reopened
            .info(&id, &Accessor::Owner, &any_langs())
            .await
            .is_ok()
    );
}
