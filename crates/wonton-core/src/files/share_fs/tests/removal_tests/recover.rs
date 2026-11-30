//! 启动时把删除到一半的东西放回原名，坏的条目不挡别的，不盖同名目录。

use super::*;

#[test]
fn files_left_halfway_through_a_delete_are_put_back() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    left_halfway(&transfers, 0, "a.txt", "photo");
    // 原来的名字已经被占了：谁都不盖。
    fs::write(transfers.join("a.txt"), "newer").unwrap();
    f.shares.recover_deleting().unwrap();
    assert_eq!(visible_in(&transfers), ["a (1).txt", "a.txt"]);
    assert_eq!(
        fs::read_to_string(transfers.join("a (1).txt")).unwrap(),
        "photo"
    );
    assert_eq!(trash_contents(&transfers), Vec::<String>::new());
}

/// 插件也可能往槽里放东西：不能挡住别的文件，不能逃出 `transfers`，也不能占核心的私有名字。
#[test]
fn one_bad_entry_does_not_hold_up_the_others() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    left_halfway(&transfers, 0, ".wonton-trash", "x");
    left_halfway(&transfers, 0, "good.txt", "photo");
    fs::create_dir(transfers.join(TRASH).join("1/album")).unwrap();
    f.shares.recover_deleting().unwrap();
    assert_eq!(
        visible_in(&transfers),
        ["album", "good.txt", "wonton-trash"]
    );
    assert!(!f.root.join("escaped").exists());
    assert_eq!(trash_contents(&transfers), Vec::<String>::new());
}

/// 放回目录时不能盖掉同名的空目录。
#[test]
fn a_directory_put_back_does_not_replace_an_empty_one() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    prepare(&transfers);
    fs::create_dir(transfers.join("album")).unwrap();
    fs::create_dir(transfers.join(TRASH).join("0/album")).unwrap();
    fs::write(transfers.join(TRASH).join("0/album/a.jpg"), "photo").unwrap();
    f.shares.recover_deleting().unwrap();
    assert_eq!(visible_in(&transfers), ["album", "album (1)"]);
    assert!(transfers.join("album (1)/a.jpg").exists());
}
