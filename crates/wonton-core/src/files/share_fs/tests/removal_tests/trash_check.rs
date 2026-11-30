//! 回收槽不像核心建的时候：删除报明确原因，启动时先放回再重建。

use super::*;

/// 有写权限的插件把 `.wonton-trash` 改名，再建一套自己的：核心不往里放东西，删除报明确的原因，重启后拿回来，假的那套交还给主人。
#[test]
fn a_trash_swapped_for_another_is_not_used_and_is_replaced_at_the_next_start() {
    let f = fixture();
    let (reference, snapshot) = deletable(&f);
    let transfers = f.root.join(TRANSFERS);
    fs::rename(transfers.join(TRASH), transfers.join("moved")).unwrap();
    for slot in 0..8 {
        fs::create_dir_all(transfers.join(TRASH).join(slot.to_string())).unwrap();
    }
    fs::write(transfers.join(TRASH).join("0/planted"), "x").unwrap();
    let refused = f
        .shares
        .delete_if_unchanged(&reference, &snapshot, &any_langs());
    assert!(matches!(refused, Err(ShareError::Io(_))), "{refused:?}");
    assert_eq!(
        fs::read_to_string(transfers.join("a.txt")).unwrap(),
        "photo"
    );

    f.shares.prepare_removal().unwrap();
    assert_eq!(
        visible_in(&transfers),
        ["a.txt", "moved", "planted"],
        "假的那套里的东西放回 transfers，空了的目录不留"
    );
    assert_eq!(
        f.shares
            .delete_if_unchanged(&reference, &snapshot, &any_langs())
            .unwrap(),
        Deleted::Removed { durable: true }
    );
}

/// NAS 的“重置权限”把回收槽改得不像核心建的，槽里还有删除到一半的文件：先放回原名，再重建，否则它就永远回不来了。
#[test]
fn a_half_deleted_file_goes_back_even_when_its_slot_no_longer_looks_ours() {
    let f = fixture();
    deletable(&f);
    let transfers = f.root.join(TRANSFERS);
    let slot = transfers.join(TRASH).join("3");
    fs::rename(transfers.join("a.txt"), slot.join("a.txt")).unwrap();
    mode(&transfers.join(TRASH), 0o777);
    mode(&slot, 0o777);

    f.shares.prepare_removal().unwrap();
    assert_eq!(
        fs::read_to_string(transfers.join("a.txt")).unwrap(),
        "photo"
    );
    assert_eq!(
        visible_in(&transfers),
        ["a.txt"],
        "放回去之后没有东西要交还"
    );
    assert!(slot.is_dir(), "回收槽重建了");
}

/// 打不开的东西不猜，跟着目录交还给主人。
#[test]
fn what_cannot_be_put_back_is_returned_with_the_directory() {
    let f = fixture();
    deletable(&f);
    let transfers = f.root.join(TRANSFERS);
    let slot = transfers.join(TRASH).join("3");
    fs::remove_dir_all(&slot).unwrap();
    fs::write(&slot, "x").unwrap();
    mode(&transfers.join(TRASH), 0o777);

    f.shares.prepare_removal().unwrap();
    assert_eq!(visible_in(&transfers), ["a.txt", "wonton-trash"]);
    assert_eq!(
        fs::read_to_string(transfers.join("wonton-trash/3")).unwrap(),
        "x"
    );
}

/// 里面只有一个槽不对也一样：换过的槽可能在任何位置。
#[test]
fn one_slot_that_is_not_private_stops_deletes() {
    let f = fixture();
    let (reference, snapshot) = deletable(&f);
    let transfers = f.root.join(TRANSFERS);
    mode(&transfers.join(TRASH).join("0"), 0o755);
    let refused = f
        .shares
        .delete_if_unchanged(&reference, &snapshot, &any_langs());
    assert!(matches!(refused, Err(ShareError::Io(_))), "{refused:?}");
    assert!(transfers.join("a.txt").exists());
    f.shares.prepare_removal().unwrap();
    assert_eq!(
        fs::metadata(transfers.join(TRASH).join("0"))
            .unwrap()
            .mode()
            & 0o777,
        0o700
    );
}

/// 属主不对也算：测试不以 root 运行，建不出别人的目录。
#[test]
fn a_directory_owned_by_someone_else_is_not_ours() {
    let f = fixture();
    f.shares.prepare_removal().unwrap();
    let dir = File::open(f.root.join(TRANSFERS).join(TRASH)).unwrap();
    let stat = rustix::fs::fstat(&dir).unwrap();
    let euid = rustix::process::geteuid().as_raw();
    assert!(removal::is_ours(&stat, euid));
    assert!(!removal::is_ours(&stat, euid + 1));
}

/// 运行中不悄悄重建：懒建出来的槽没有占位文件，磁盘写满时又改不进长名字。
#[test]
fn a_missing_trash_is_reported_and_not_rebuilt_while_running() {
    let f = fixture();
    let (reference, snapshot) = deletable(&f);
    let transfers = f.root.join(TRANSFERS);
    fs::remove_dir_all(transfers.join(TRASH)).unwrap();
    let refused = f
        .shares
        .delete_if_unchanged(&reference, &snapshot, &any_langs());
    assert!(matches!(refused, Err(ShareError::Io(_))), "{refused:?}");
    assert!(transfers.join("a.txt").exists());
    assert!(!transfers.join(TRASH).exists());
}

#[test]
fn a_slot_without_its_placeholder_is_reported() {
    let f = fixture();
    let (reference, snapshot) = deletable(&f);
    let transfers = f.root.join(TRANSFERS);
    fs::remove_file(transfers.join(TRASH).join("0").join(removal::keep_name())).unwrap();
    let refused = f
        .shares
        .delete_if_unchanged(&reference, &snapshot, &any_langs());
    assert!(matches!(refused, Err(ShareError::Io(_))), "{refused:?}");
    assert!(transfers.join("a.txt").exists());
    f.shares.prepare_removal().unwrap();
    assert!(
        transfers
            .join(TRASH)
            .join("0")
            .join(removal::keep_name())
            .exists()
    );
}
