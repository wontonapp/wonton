//! 各子模块共用的回收槽夹具。

use std::os::unix::fs::PermissionsExt;

use super::*;

/// 回收槽里留着东西，就像改名之后崩溃了。
pub(super) fn left_halfway(transfers: &std::path::Path, slot: usize, name: &str, content: &str) {
    prepare(transfers);
    fs::write(transfers.join(format!("{TRASH}/{slot}/{name}")), content).unwrap();
}

pub(super) fn prepare(transfers: &std::path::Path) {
    let dir = File::open(transfers).unwrap();
    removal::prepare_trash(dir.as_fd(), &any_langs()).unwrap();
}

pub(super) type Plant<'a> = &'a dyn Fn(&std::path::Path);

/// 一个放好的文件，以及删它要用的引用和样子。
pub(super) fn deletable(f: &Fixture) -> (ShareRef, Snapshot) {
    f.shares.prepare_removal().unwrap();
    let transfers = f.root.join(TRANSFERS);
    fs::write(transfers.join("a.txt"), "photo").unwrap();
    let reference = reference("transfers/a.txt");
    let snapshot = f.shares.open(&reference).unwrap().snapshot;
    (reference, snapshot)
}

pub(super) fn mode(path: &std::path::Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}
