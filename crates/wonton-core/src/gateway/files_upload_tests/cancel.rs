//! 取消上传就忘掉它。

use super::*;

#[tokio::test]
async fn cancelling_forgets_the_upload() {
    let (home, _, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hel").await;
    let reply = home.send(home.tus(Method::DELETE, &id)).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let reply = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(reply.error_kind(), "file_unknown");
}
