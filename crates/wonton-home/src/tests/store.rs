//! 状态文件只允许一个写入者，重启后邀请保留。

use super::*;

#[test]
fn state_lock_prevents_two_writers_and_preserves_invites_after_restart() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("state.json");
    let mut store = Store::open(path.clone()).unwrap();
    store.data.invites = BTreeMap::from([("digest".into(), 123)]);
    store.save().unwrap();
    assert!(Store::open(path.clone()).is_err());
    drop(store);
    assert_eq!(Store::open(path).unwrap().data.invites["digest"], 123);
}
