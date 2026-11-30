//! 读不出来就报错：Bot 记录坏了回 500，非法的 after 直接 400 不挂长轮询。

use super::*;

#[tokio::test]
async fn corrupt_bot_records_fail_instead_of_reporting_an_empty_snapshot() {
    let h = Home::start(Duration::from_secs(60)).await;
    let path = h
        .gateway
        .plugins
        .data_dir()
        .join("plugins/bots/app.activity.json");
    std::fs::write(path, "not json").unwrap();
    let response = h
        .app
        .clone()
        .oneshot(h.request(None, Some(h.peer)))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(response.headers()["x-wonton-error"], "storage");
}

#[tokio::test]
async fn malformed_revisions_do_not_start_long_polls() {
    let h = Home::start(Duration::from_secs(60)).await;
    for after in ["-1", "18446744073709551616", "invalid"] {
        let mut request = h.request(None, Some(h.peer));
        *request.uri_mut() = format!("{BOT_ACTIVITY_PATH}?after={after}")
            .parse()
            .unwrap();
        let response = tokio::time::timeout(Duration::from_secs(2), h.app.clone().oneshot(request))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
