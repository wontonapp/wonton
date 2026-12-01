//! 打开共享文件夹里的文件：只有普通文件、不跟随软链接。

use super::*;

#[test]
fn opens_regular_files_with_their_snapshot() {
    let f = fixture();
    let opened = f.shares.open(&reference("photos/2025/a.jpg")).unwrap();
    assert_eq!(opened.snapshot.size, 5);
    assert_eq!(read(opened), "photo");
}

#[test]
fn a_symlink_anywhere_on_the_path_is_refused() {
    let f = fixture();
    let outside = f.root.parent().unwrap().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("secret"), "secret").unwrap();
    // 有写权限的插件把子目录换成软链接，或者放一个指向外面的文件软链接。
    symlink(&outside, f.root.join("photos/link")).unwrap();
    symlink(outside.join("secret"), f.root.join("photos/file")).unwrap();
    // 共享文件夹自己也可能是软链接（比如主人上次手工留下的）。
    symlink(&outside, f.root.join("linked")).unwrap();
    for path in ["photos/link/secret", "photos/file", "linked/secret"] {
        let err = f.shares.open(&reference(path)).unwrap_err();
        assert!(matches!(err, ShareError::Refused(_)), "{path}: {err}");
    }
}

#[test]
fn only_regular_files_open() {
    let f = fixture();
    let err = f.shares.open(&reference("photos/2025")).unwrap_err();
    assert!(matches!(err, ShareError::Refused(_)), "{err}");
    let fifo = f.root.join("photos/fifo");
    rustix::fs::mknodat(
        CWD,
        &fifo,
        rustix::fs::FileType::Fifo,
        Mode::from_raw_mode(0o644),
        0,
    )
    .unwrap();
    // 不能卡在等写端上。
    let err = f.shares.open(&reference("photos/fifo")).unwrap_err();
    assert!(matches!(err, ShareError::Refused(_)), "{err}");
}

#[test]
fn missing_files_and_directories_are_gone() {
    let f = fixture();
    for path in ["photos/2025/b.jpg", "photos/2024/a.jpg", "missing/a.jpg"] {
        let err = f.shares.open(&reference(path)).unwrap_err();
        assert!(matches!(err, ShareError::Gone), "{path}: {err}");
    }
    // 上级目录被换成了文件。
    let err = f
        .shares
        .open(&reference("photos/2025/a.jpg/x"))
        .unwrap_err();
    assert!(matches!(err, ShareError::Gone), "{err}");
}

/// 不打开就拒绝：打开 socket 报的是 `ENXIO`，类别就错了；设备、管道打开本身有副作用。
#[test]
fn sockets_are_refused_without_opening_them() {
    let f = fixture();
    let socket = f.root.join("photos/socket");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let err = f.shares.open(&reference("photos/socket")).unwrap_err();
    assert!(matches!(err, ShareError::Refused(_)), "{err}");
    let err = f.shares.open(&reference("photos/socket/x")).unwrap_err();
    assert!(matches!(err, ShareError::Gone), "{err}");
}
