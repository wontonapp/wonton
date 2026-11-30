//! 私有临时名字上被放了别的东西：清掉重放，别人的目录整个交还。

use super::*;

/// 私有的临时名字上不是普通文件：清掉重放，否则这个上传永远放不进去。不是文件和空目录的不递归地删：插件可能把别人的目录改名过来，
/// 而核心可能以 root 运行。
#[test]
fn whatever_sits_on_a_temporary_name_is_cleared() {
    use std::os::unix::net::UnixListener;
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let temp = |id: &str| transfers.join(format!("{UPLOAD_TEMP_PREFIX}{id}"));
    let plant: [(&str, Plant); 3] = [
        ("empty", &|path| fs::create_dir(path).unwrap()),
        ("link", &|path| {
            std::os::unix::fs::symlink("/etc/passwd", path).unwrap();
        }),
        ("socket", &|path| {
            UnixListener::bind(path).unwrap();
        }),
    ];
    for (id, planted) in plant {
        planted(&temp(id));
        let size = put_upload(&f, id, "hello");
        let (name, _) = place(&f, id, size, &format!("{id}.txt")).unwrap();
        assert_eq!(
            fs::read_to_string(transfers.join(name)).unwrap(),
            "hello",
            "{id}"
        );
        f.shares.remove_upload_temp(id).unwrap();
        assert!(!temp(id).exists(), "{id}");

        // 清理走的也是同一条路。
        planted(&temp(id));
        f.shares.remove_upload_temp(id).unwrap();
        assert!(fs::symlink_metadata(temp(id)).is_err(), "{id}");
    }
    assert!(fs::metadata("/etc/passwd").is_ok());
}

/// 别人的目录被改名到临时名字上：一个文件都不能删，改个看得见的名字交还给主人，上传照常放。
#[test]
fn a_directory_moved_onto_a_temporary_name_is_handed_back_whole() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let temp = transfers.join(format!("{UPLOAD_TEMP_PREFIX}{ID}"));
    let visible = format!("wonton-upload-{ID}");
    let plant = || {
        fs::create_dir_all(temp.join("deep")).unwrap();
        fs::write(temp.join("deep/album.jpg"), "the owner's").unwrap();
    };
    plant();
    let size = put_upload(&f, ID, "hello");
    place(&f, ID, size, "a.txt").unwrap();
    assert_eq!(
        fs::read_to_string(transfers.join(&visible).join("deep/album.jpg")).unwrap(),
        "the owner's"
    );
    f.shares.remove_upload_temp(ID).unwrap();

    // 清理走的也是同一条路，名字被占就加序号。
    plant();
    f.shares.remove_upload_temp(ID).unwrap();
    assert!(!temp.exists());
    assert_eq!(
        fs::read_to_string(
            transfers
                .join(format!("{visible} (1)"))
                .join("deep/album.jpg")
        )
        .unwrap(),
        "the owner's"
    );
}
