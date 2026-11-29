//! 删除前核对还是不是那次上传的文件。

use super::*;

#[tokio::test]
async fn delete_verifies_the_upload_is_still_the_same_file() {
    let home = home().await;
    let id = home.f.uploaded("a.txt", b"mine");
    let path = home.f.home_dir().join("transfers/a.txt");
    assert_eq!(
        home.call(Method::DELETE, &info(&id)).await.status,
        StatusCode::NO_CONTENT
    );
    assert!(!path.exists());
    assert_eq!(home.get(&info(&id)).await.error_kind(), "file_unknown");

    let id = home.f.uploaded("a.txt", b"mine");
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, "the owner's other file").unwrap();
    let reply = home.call(Method::DELETE, &info(&id)).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.error_kind(), "file_changed");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "the owner's other file"
    );
    assert_eq!(home.get(&info(&id)).await.error_kind(), "file_unknown");
}
