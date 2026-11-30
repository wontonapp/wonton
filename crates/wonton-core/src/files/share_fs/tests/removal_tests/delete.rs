//! 正常删除、槽卡住，以及核对之后名字被换掉。

use super::*;

/// 正常删除不留下任何东西，槽也空出来了。
#[test]
fn a_delete_leaves_nothing_behind() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    f.shares.prepare_removal().unwrap();
    fs::write(transfers.join("a.txt"), "photo").unwrap();
    let target = reference("transfers/a.txt");
    let snapshot = f.shares.open(&target).unwrap().snapshot;
    assert_eq!(
        f.shares
            .delete_if_unchanged(&target, &snapshot, &any_langs())
            .unwrap(),
        Deleted::Removed { durable: true }
    );
    assert_eq!(visible_in(&transfers), Vec::<String>::new());
    assert_eq!(trash_contents(&transfers), Vec::<String>::new());
}

/// 一个槽放不回去（比如文件系统出错）不挡别的删除。
#[test]
fn a_stuck_slot_does_not_stop_deletes() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    left_halfway(&transfers, 0, "stuck.txt", "stuck");
    fs::write(transfers.join("a.txt"), "photo").unwrap();
    let target = reference("transfers/a.txt");
    let snapshot = f.shares.open(&target).unwrap().snapshot;
    assert_eq!(
        f.shares
            .delete_if_unchanged(&target, &snapshot, &any_langs())
            .unwrap(),
        Deleted::Removed { durable: true }
    );
    assert_eq!(trash_contents(&transfers), ["0/stuck.txt"]);

    // 槽全占着：如实报错，文件不动。
    for slot in 1..8 {
        left_halfway(&transfers, slot, "stuck.txt", "stuck");
    }
    fs::write(transfers.join("b.txt"), "photo").unwrap();
    let target = reference("transfers/b.txt");
    let snapshot = f.shares.open(&target).unwrap().snapshot;
    let refused = f
        .shares
        .delete_if_unchanged(&target, &snapshot, &any_langs());
    assert!(matches!(refused, Err(ShareError::Io(_))), "{refused:?}");
    assert!(transfers.join("b.txt").exists());
}

/// 核对之后、删之前名字被换掉了：不删换上来的文件。
#[test]
fn deleting_what_was_swapped_in_at_the_last_moment_puts_it_back() {
    let f = fixture();
    f.shares.prepare_removal().unwrap();
    let dir_path = f.root.join(TRANSFERS);
    fs::write(dir_path.join("a.jpg"), "photo").unwrap();
    let target = reference("transfers/a.jpg");
    let original = f.shares.open(&target).unwrap().snapshot;
    fs::remove_file(dir_path.join("a.jpg")).unwrap();
    fs::write(dir_path.join("a.jpg"), "the owner's new file").unwrap();
    let dir = f.shares.open_dir(TRANSFERS, &[]).unwrap();
    let dir = dir.as_fd();
    assert_eq!(
        removal::remove_if_same(dir, dir, "a.jpg", &original, &any_langs()).unwrap(),
        Deleted::Changed
    );
    assert_eq!(visible_in(&dir_path), ["a.jpg"]);
    assert_eq!(
        fs::read_to_string(dir_path.join("a.jpg")).unwrap(),
        "the owner's new file"
    );

    // 换成了目录也放回去。
    fs::remove_file(dir_path.join("a.jpg")).unwrap();
    fs::create_dir(dir_path.join("a.jpg")).unwrap();
    assert_eq!(
        removal::remove_if_same(dir, dir, "a.jpg", &original, &any_langs()).unwrap(),
        Deleted::Changed
    );
    assert!(dir_path.join("a.jpg").is_dir());

    // 放回去时原来的名字又有了文件：谁都不盖。
    fs::remove_dir(dir_path.join("a.jpg")).unwrap();
    fs::write(dir_path.join("moved"), "moved aside").unwrap();
    fs::write(dir_path.join("a.jpg"), "newer").unwrap();
    assert_eq!(
        removal::put_back(dir, "moved", dir, "a.jpg", &any_langs()).unwrap(),
        "a (1).jpg"
    );
    assert_eq!(visible_in(&dir_path), ["a (1).jpg", "a.jpg"]);
    assert_eq!(
        fs::read_to_string(dir_path.join("a (1).jpg")).unwrap(),
        "moved aside"
    );

    assert_eq!(
        removal::remove_if_same(dir, dir, "gone.jpg", &original, &any_langs()).unwrap(),
        Deleted::AlreadyGone
    );
}

/// 文件已经删了，目录没能确认落盘：不能报“没删”，否则审计和记录都错。
#[test]
fn a_delete_that_cannot_be_confirmed_on_disk_still_counts_as_removed() {
    let f = fixture();
    let (reference, snapshot) = deletable(&f);
    super::DIR_SYNC_FAILS.set(Some("a.txt".to_owned()));
    let deleted = f
        .shares
        .delete_if_unchanged(&reference, &snapshot, &any_langs());
    super::DIR_SYNC_FAILS.set(None);
    assert_eq!(deleted.unwrap(), Deleted::Removed { durable: false });
    assert!(!f.root.join(TRANSFERS).join("a.txt").exists());
}
