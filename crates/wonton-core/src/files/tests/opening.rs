use super::super::test_support::Fixture;

#[tokio::test]
async fn opening_does_not_create_a_shared_transfer_directory() {
    let f = Fixture::new();
    assert!(!f.shares_dir.join("transfers").exists());
    let home = crate::private_home::ensure(f.dir.path(), "alice", f.owner).unwrap();
    std::os::unix::fs::symlink(f.dir.path(), home.join("transfers")).unwrap();
    assert!(f.files.home_shares("alice", true).is_err());
}
