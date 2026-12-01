//! 跨卷复制：收敛到放好的那个文件，残留不影响下一次。

use super::*;

/// 跨卷的路径：单元测试里造不出第二个卷，让链接这一步报不在同一个卷上（ADR-0020 的“验证结果”有两个真卷上的结果）。
#[test]
fn copying_across_volumes_converges_and_leaves_nothing_behind() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let temp = format!("{UPLOAD_TEMP_PREFIX}{ID}");
    // 上次崩溃留下的半个文件不影响这次。
    fs::write(transfers.join(&temp), "half").unwrap();
    let (name, snapshot) = copy_upload(&f, "content", "big.bin");
    assert_eq!(name, "big.bin");
    assert_eq!(snapshot.size, 7);
    assert_eq!(
        fs::read_to_string(transfers.join("big.bin")).unwrap(),
        "content"
    );

    // 放好了但记录没写成：再来一次认得出临时文件放好的那个，不多复制一份。
    let placing = temp_inode(&f);
    assert_eq!(
        copy_again(&f, "content", "big.bin", placing),
        (name, snapshot)
    );
    assert_eq!(names_in(&transfers), [temp.as_str(), "big.bin"]);

    f.shares.remove_upload_temp(ID).unwrap();
    f.shares.remove_upload_temp(ID).unwrap();
    assert_eq!(names_in(&transfers), ["big.bin"]);
}

/// 放好之后主人改了内容，大小和声明的不一样了：还是放好的那个文件，不再复制成 `big (1).bin`。同一个卷上的路径也是这样。
#[test]
fn a_placed_copy_the_owner_edited_is_not_copied_again() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    copy_upload(&f, "content", "big.bin");
    fs::write(transfers.join("big.bin"), "content, and more").unwrap();
    let placing = temp_inode(&f);
    let (name, snapshot) = copy_again(&f, "content", "big.bin", placing);
    assert_eq!((name.as_str(), snapshot.size), ("big.bin", 17));
    assert_eq!(visible_in(&transfers), ["big.bin"]);
}

/// 没走到链接这一步的临时文件有别的硬链接（插件能链接它）：那不是放好的文件，不能登记成完整的。
#[test]
fn a_short_temporary_file_with_another_link_does_not_count_as_placed() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let temp = transfers.join(format!("{UPLOAD_TEMP_PREFIX}{ID}"));
    fs::write(&temp, "half").unwrap();
    fs::hard_link(&temp, transfers.join("other")).unwrap();
    let (name, snapshot) = copy_upload(&f, "content", "big.bin");
    assert_eq!((name.as_str(), snapshot.size), ("big.bin", 7));
    assert_eq!(fs::read_to_string(transfers.join("other")).unwrap(), "half");
}

/// 上次的临时文件被删了，插件自己建了一个，再硬链接到公开的名字上：不是记下的那个 inode，不能算放好了。
#[test]
fn a_temporary_file_someone_planted_does_not_count_as_placed() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let temp = transfers.join(format!("{UPLOAD_TEMP_PREFIX}{ID}"));
    fs::write(&temp, "planted").unwrap();
    fs::hard_link(&temp, transfers.join("invoice.pdf")).unwrap();
    let recorded = temp_inode(&f).map(|inode| inode + 1);
    let (name, snapshot) = copy_again(&f, "content", "big.bin", recorded);
    assert_eq!((name.as_str(), snapshot.size), ("big.bin", 7));
    assert_eq!(
        fs::read_to_string(transfers.join("big.bin")).unwrap(),
        "content"
    );
}
