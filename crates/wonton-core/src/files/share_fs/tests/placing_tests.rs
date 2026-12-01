//! 放置上传：链接数据、重名编号，不改主人已有的名字。

use super::*;

#[test]
fn placing_links_the_data_and_numbers_duplicates() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let size = put_upload(&f, ID, "one");
    let (first, _) = place(&f, ID, size, "a.txt").unwrap();
    let size = put_upload(&f, OTHER_ID, "two");
    let (second, snapshot) = place(&f, OTHER_ID, size, "a.txt").unwrap();
    assert_eq!((first.as_str(), second.as_str()), ("a.txt", "a (1).txt"));
    assert_eq!(snapshot.size, 3);
    assert_eq!(fs::read_to_string(transfers.join("a.txt")).unwrap(), "one");
    assert_eq!(
        fs::read_to_string(transfers.join("a (1).txt")).unwrap(),
        "two"
    );
    assert!(uploads(&f).join(ID).exists(), "写好记录之后才删数据");
}

/// 放好了但记录没写成（磁盘满、崩溃）：再放一次还是那个文件，不多出一份。
#[test]
fn placing_again_finds_what_was_already_placed() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let size = put_upload(&f, ID, "one");
    let (name, snapshot) = place(&f, ID, size, "a.txt").unwrap();
    assert_eq!(place(&f, ID, size, "a.txt").unwrap(), (name, snapshot));
    assert_eq!(visible_in(&transfers), ["a.txt"]);

    // 这期间主人改了名：认得出来。
    fs::rename(transfers.join("a.txt"), transfers.join("b.txt")).unwrap();
    assert_eq!(place(&f, ID, size, "a.txt").unwrap().0, "b.txt");
    assert_eq!(visible_in(&transfers), ["b.txt"]);

    // 删掉了：算没放过。
    fs::remove_file(transfers.join("b.txt")).unwrap();
    assert_eq!(place(&f, ID, size, "a.txt").unwrap().0, "a.txt");

    f.shares.remove_upload_temp(ID).unwrap();
    assert_eq!(names_in(&transfers), ["a.txt"]);
}

#[test]
fn placing_never_replaces_what_the_owner_has() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    fs::write(transfers.join("a.txt"), "the owner's").unwrap();
    let size = put_upload(&f, ID, "new");
    assert_eq!(place(&f, ID, size, "a.txt").unwrap().0, "a (1).txt");
    assert_eq!(
        fs::read_to_string(transfers.join("a.txt")).unwrap(),
        "the owner's"
    );
}

#[test]
fn placing_does_not_write_through_a_symlink_with_the_same_name() {
    let f = fixture();
    let outside = f.root.parent().unwrap().join("outside");
    fs::write(&outside, "keep").unwrap();
    // 有写权限的插件在 transfers 里放好软链接，等主人上传同名文件。
    symlink(&outside, f.root.join(TRANSFERS).join("a.txt")).unwrap();
    let size = put_upload(&f, ID, "new");
    assert_eq!(place(&f, ID, size, "a.txt").unwrap().0, "a (1).txt");
    assert_eq!(fs::read_to_string(&outside).unwrap(), "keep");
}

#[test]
fn placing_refuses_a_transfers_folder_that_is_a_symlink() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    fs::remove_dir(&transfers).unwrap();
    let outside = f.root.parent().unwrap().join("outside");
    fs::create_dir(&outside).unwrap();
    symlink(&outside, &transfers).unwrap();
    let size = put_upload(&f, ID, "new");
    let err = place(&f, ID, size, "a.txt").unwrap_err();
    assert!(matches!(err, ShareError::Refused(_)), "{err}");
    assert!(
        uploads(&f).join(ID).exists(),
        "放不进去时文件还留着，之后还能再放"
    );
    assert!(fs::read_dir(&outside).unwrap().next().is_none());
}

/// tusd 的目录归 `PUID`：数据被换成软链接时，以 root 运行的核心不能把链接指向的文件放进 `transfers`。
#[test]
fn placing_refuses_data_that_is_not_a_regular_file_of_the_declared_size() {
    let f = fixture();
    let secret = f.root.parent().unwrap().join("matrix-jwt.pem");
    fs::write(&secret, "secret").unwrap();
    symlink(&secret, uploads(&f).join(ID)).unwrap();
    let err = place(&f, ID, 6, "a.txt").unwrap_err();
    assert!(matches!(err, ShareError::Refused(_)), "{err}");

    let size = put_upload(&f, OTHER_ID, "short");
    let err = place(&f, OTHER_ID, size + 1, "a.txt").unwrap_err();
    assert!(matches!(err, ShareError::Io(_)), "{err}");

    let err = place(&f, "77777777777777777777777775", 0, "a.txt").unwrap_err();
    assert!(matches!(err, ShareError::Gone), "{err}");
    assert!(names_in(&f.root.join(TRANSFERS)).is_empty());
}
