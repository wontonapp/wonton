//! 各子模块共用的共享文件夹夹具。

use super::*;

pub(super) struct Fixture {
    pub(super) _dir: tempfile::TempDir,
    pub(super) root: PathBuf,
    pub(super) shares: Shares,
    pub(super) owner: Owner,
}

pub(super) fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("shares");
    fs::create_dir_all(root.join("photos/2025")).unwrap();
    fs::create_dir_all(root.join(TRANSFERS)).unwrap();
    fs::write(root.join("photos/2025/a.jpg"), "photo").unwrap();
    let meta = fs::metadata(&root).unwrap();
    let owner = Owner {
        uid: meta.uid(),
        gid: meta.gid(),
    };
    Fixture {
        shares: Shares::new(root.clone()),
        root,
        owner,
        _dir: dir,
    }
}

pub(super) fn reference(path: &str) -> ShareRef {
    ShareRef::parse(&format!("wonton-share:{path}")).unwrap()
}

pub(super) fn read(opened: Opened) -> String {
    let mut text = String::new();
    let mut file = opened.file;
    file.read_to_string(&mut text).unwrap();
    text
}

pub(super) const ID: &str = "aaaqeayeaudaocajbifqydiob4";
pub(super) const OTHER_ID: &str = "77777777777777777777777774";

pub(super) fn uploads(f: &Fixture) -> PathBuf {
    let path = f.root.parent().unwrap().join("uploads");
    fs::create_dir_all(&path).unwrap();
    path
}

pub(super) fn put_upload(f: &Fixture, id: &str, text: &str) -> u64 {
    fs::write(uploads(f).join(id), text).unwrap();
    text.len() as u64
}

pub(super) fn place(
    f: &Fixture,
    id: &str,
    size: u64,
    name: &str,
) -> Result<(String, Snapshot), ShareError> {
    f.shares.place_upload(
        &uploads(f),
        id,
        size,
        Names {
            preferred: name,
            owner: f.owner,
            placing_inode: None,
        },
        &any_langs(),
        &mut |_, _| Ok(()),
    )
}

pub(super) fn names_in(path: &std::path::Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// 回收槽里的东西，`槽/名字`，占位文件除外。
pub(super) fn trash_contents(transfers: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    for slot in fs::read_dir(transfers.join(TRASH)).unwrap() {
        let slot = slot.unwrap();
        for entry in fs::read_dir(slot.path()).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            if name != removal::keep_name() {
                found.push(format!(
                    "{}/{name}",
                    slot.file_name().into_string().unwrap()
                ));
            }
        }
    }
    found.sort();
    found
}

/// 主人看得到的名字：核心的临时文件留到写好记录之后才删。
pub(super) fn visible_in(path: &std::path::Path) -> Vec<String> {
    let mut names = names_in(path);
    names.retain(|name| !name.starts_with(PRIVATE_PREFIX));
    names
}

pub(super) fn copy_upload(f: &Fixture, text: &str, name: &str) -> (String, Snapshot) {
    copy_again(f, text, name, None)
}

/// 现在的临时文件的 inode。
pub(super) fn temp_inode(f: &Fixture) -> Option<u64> {
    let temp = format!("{UPLOAD_TEMP_PREFIX}{ID}");
    Some(
        fs::metadata(f.root.join(TRANSFERS).join(temp))
            .unwrap()
            .ino(),
    )
}

/// `placing_inode`：上次走到链接这一步时记下的 inode。
pub(super) fn copy_again(
    f: &Fixture,
    text: &str,
    name: &str,
    placing_inode: Option<u64>,
) -> (String, Snapshot) {
    let size = put_upload(f, ID, text);
    let source = open_regular(open_absolute(&uploads(f), "上传目录").unwrap().as_fd(), ID).unwrap();
    assert_eq!(source.snapshot.size, size);
    let dir = f.shares.open_dir(TRANSFERS, &[]).unwrap();
    let names = Names {
        preferred: name,
        owner: f.owner,
        placing_inode,
    };
    placing::through_temp(
        &source,
        ID,
        dir.as_fd(),
        names,
        &any_langs(),
        &mut |_, _| Ok(()),
        |_| Ok(None),
    )
    .unwrap()
}
