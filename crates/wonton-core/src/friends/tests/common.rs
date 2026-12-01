use super::super::Friends;

pub(super) const ALICE: &str = "@alice:one.example.test";
pub(super) const BOB: &str = "@alice:two.example.test";

pub(super) fn open(temp: &tempfile::TempDir) -> Friends {
    Friends::open(temp.path().join("core/friends.json")).unwrap()
}

pub(super) fn accept(store: &Friends, user_id: &str, username: &str) -> super::super::FriendRecord {
    store
        .accept_candidate(user_id, None, 10, |_| false, || Ok(username.to_owned()))
        .unwrap()
}
