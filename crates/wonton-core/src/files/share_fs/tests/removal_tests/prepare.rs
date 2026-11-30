//! 启动时提前建好回收槽和占位文件，名字上挡着的东西清掉。

use super::*;

/// 启动时建不了回收槽要报错。名字上放的不是目录就清掉，否则一个插件就能让核心起不来。
#[test]
fn slots_are_made_ahead_of_time_and_taken_back_from_whatever_sits_on_the_name() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    fs::write(transfers.join(TRASH), "planted").unwrap();
    f.shares.prepare_removal().unwrap();
    assert!(transfers.join(TRASH).join("0").is_dir());
    assert_eq!(
        fs::metadata(transfers.join(TRASH)).unwrap().mode() & 0o777,
        0o700
    );

    fs::remove_dir_all(f.root.join(TRANSFERS)).unwrap();
    let missing = f.shares.prepare_removal();
    assert!(missing.is_err(), "transfers 不在时要报错");
}

/// 槽里一直有一个名字最长的占位文件，目录才一直有块，磁盘写满时长名字也改得进去（ADR-0020 的“验证结果”）。它不算槽里有东西，也不会被
/// 当成删除到一半的文件放回去。
#[test]
fn a_slot_keeps_its_placeholder_and_still_counts_as_empty() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    assert_eq!(removal::keep_name().len(), 255);
    f.shares.prepare_removal().unwrap();
    f.shares.prepare_removal().unwrap();
    let keep = transfers.join(TRASH).join("7").join(removal::keep_name());
    assert!(keep.is_file());

    f.shares.recover_deleting().unwrap();
    assert!(keep.is_file());
    assert_eq!(visible_in(&transfers), Vec::<String>::new());

    fs::write(transfers.join("a.txt"), "photo").unwrap();
    let dir = File::open(&transfers).unwrap();
    let opened = open_regular(dir.as_fd(), "a.txt").unwrap();
    assert_eq!(
        removal::remove_if_same(
            dir.as_fd(),
            dir.as_fd(),
            "a.txt",
            &opened.snapshot,
            &any_langs()
        )
        .unwrap(),
        Deleted::Removed { durable: true }
    );
    assert!(
        transfers
            .join(TRASH)
            .join("0")
            .join(removal::keep_name())
            .is_file()
    );
}
