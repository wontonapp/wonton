//! 发到设备只发链接。

use super::*;

#[tokio::test]
async fn sending_to_devices_posts_only_the_link() {
    let home = home().await;
    let id = home.f.shared_with_owner("photos/a.jpg", b"photo");
    let path = format!("{}/send-to-devices", info(&id));
    let reply = home.post(&path, &json!({})).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(*home.f.host.notices.lock().unwrap(), [id.link()]);

    home.f.host.notices_broken.store(true, Ordering::SeqCst);
    let reply = home.post(&path, &json!({})).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.error_kind(), "service_unavailable");

    let bots_only = home.f.shared_with_bot("photos/b.jpg", "hermes");
    let reply = home
        .post(&format!("{}/send-to-devices", info(&bots_only)), &json!({}))
        .await;
    assert_eq!(reply.error_kind(), "not_shared");
}
