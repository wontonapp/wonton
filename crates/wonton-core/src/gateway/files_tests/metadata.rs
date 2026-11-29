//! 文件信息回报当前离线状态。

use super::*;

#[tokio::test]
async fn info_reports_what_the_file_is_now() {
    let home = home().await;
    let id = home.f.shared_with_owner("photos/a.jpg", b"photo");
    let reply = home.get(&info(&id)).await;
    let parsed: FileInfo = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(parsed.id, id);
    assert_eq!(parsed.name, "a.jpg");
    assert_eq!(parsed.size, Some(5));
    assert_eq!(parsed.mime_type.as_deref(), Some("image/jpeg"));
    assert_eq!(parsed.source, FileSource::Device);
    assert!(parsed.has_thumbnail);
    assert_eq!(reply.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");

    home.f.put("photos/a.jpg", b"longer now");
    let reply = home.get(&info(&id)).await;
    assert_eq!(reply.json()["size"], 10);
}
