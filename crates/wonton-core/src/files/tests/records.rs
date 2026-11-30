use wonton_protocol::FileFailure;

use super::super::Failure;
use super::super::record::Accessor;
use super::super::test_support::{Fixture, share};
use super::common::{hermes, kind};
use crate::files::test_support::any_langs;

/// inode 用完是 `ENOSPC`；配额满了是 `EDQUOT`，NAS 上常见。
#[test]
fn a_full_disk_or_quota_on_the_records_reads_as_storage_full() {
    use rustix::io::Errno;
    let failure = |errno: Errno| {
        Failure::from(super::record::RegistryError::Store(
            crate::plugin::store::StoreError::Io {
                path: "records".into(),
                source: std::io::Error::from_raw_os_error(errno.raw_os_error()),
            },
        ))
        .kind
    };
    assert_eq!(failure(Errno::NOSPC), FileFailure::StorageFull);
    assert_eq!(failure(Errno::DQUOT), FileFailure::StorageFull);
    assert_eq!(failure(Errno::IO), FileFailure::Internal);
}

#[tokio::test]
async fn a_deleted_file_keeps_its_record_so_cards_can_say_why() {
    let f = Fixture::new();
    let id = f.shared_with_owner("photos/a.jpg", b"photo");
    std::fs::remove_file(f.shares_dir.join("photos/a.jpg")).unwrap();
    assert_eq!(
        kind(f.files.info(&id, &Accessor::Owner, &any_langs()).await),
        FileFailure::FileGone
    );
    // 同一路径放了新文件：编号指向路径，下载到的是当前内容。
    f.put("photos/a.jpg", b"new content");
    let info = f
        .files
        .info(&id, &Accessor::Owner, &any_langs())
        .await
        .unwrap();
    assert_eq!(info.size, Some(11));
}

#[tokio::test]
async fn a_shared_file_stays_available_without_its_plugin() {
    let f = Fixture::new();
    f.put("photos/a.jpg", b"photo");
    let record = f
        .files
        .register_share(&hermes(), share("photos/a.jpg"), None, None, &any_langs())
        .await
        .unwrap();
    f.files
        .share_with_owner(&record.id, "hermes", &any_langs())
        .await
        .unwrap();
    // 假核心里没有任何插件在运行。
    assert!(
        f.files
            .info(&record.id, &Accessor::Owner, &any_langs())
            .await
            .is_ok()
    );
}
