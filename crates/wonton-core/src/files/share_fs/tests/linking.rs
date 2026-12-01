//! 链接之后核对：名字或数据在中间被换掉时不认。

use super::*;

/// 链接之后、核对之前，别人（Samba 另存、插件）把自己的文件改名到了这个名字上：报错，不删它。
#[test]
fn a_file_swapped_onto_the_target_name_is_left_alone() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let dir = f.shares.open_dir(TRANSFERS, &[]).unwrap();
    fs::write(transfers.join("theirs"), "theirs").unwrap();
    fs::write(transfers.join("ours"), "ours").unwrap();
    let ours = fs::File::open(transfers.join("ours")).unwrap();
    // 把“名字上已经是别的文件”造出来：链接的是别的文件，核对的是 `ours`。
    let err = link_checked(
        dir.as_fd(),
        "theirs",
        "a.txt",
        &ours,
        &any_langs(),
        &mut |_, _| Ok(()),
    )
    .unwrap_err();
    assert!(matches!(err, ShareError::Refused(_)), "{err}");
    assert_eq!(
        fs::read_to_string(transfers.join("a.txt")).unwrap(),
        "theirs"
    );
}

/// 打开之后、链接之前，数据被换了（tusd 的目录归 `PUID`）：换上来的文件进不了 `transfers`，原地也不动。
#[test]
fn data_swapped_after_opening_is_not_placed() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    put_upload(&f, ID, "real");
    let data_dir = open_absolute(&uploads(&f), "上传目录").unwrap();
    let source = open_regular(data_dir.as_fd(), ID).unwrap();
    fs::remove_file(uploads(&f).join(ID)).unwrap();
    fs::write(uploads(&f).join(ID), "swapped").unwrap();
    let dir = f.shares.open_dir(TRANSFERS, &[]).unwrap();
    let temp = format!("{UPLOAD_TEMP_PREFIX}{ID}");
    let err = link_to_temp(
        data_dir.as_fd(),
        ID,
        dir.as_fd(),
        &temp,
        &source.file,
        &any_langs(),
    )
    .unwrap_err();
    assert!(matches!(err, ShareError::Refused(_)), "{err}");
    assert!(names_in(&transfers).is_empty());
    assert_eq!(fs::read_to_string(uploads(&f).join(ID)).unwrap(), "swapped");
}
