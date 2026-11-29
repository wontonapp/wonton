//! Bot 发消息的频率和计数范围。

use super::*;

#[tokio::test]
async fn the_bot_bursts_and_then_gets_limited() {
    let home = Home::start(SendLimits::default()).await;
    home.seed_room(ROOM);
    for txn in 0..10 {
        let (status, _, body) = home.bot_says(ROOM, &format!("t{txn}")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    assert_eq!(home.fake.state().sent.len(), 10, "十条都到了上游");
    let (status, _, body) = home.bot_says(ROOM, "t10").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["errcode"], "M_LIMIT_EXCEEDED");
    let retry_after_ms = body["retry_after_ms"]
        .as_u64()
        .expect("要带 retry_after_ms");
    assert!(
        0 < retry_after_ms && retry_after_ms <= 3000,
        "每分钟 20 条，等回一个令牌最多 3 秒：{retry_after_ms}"
    );
    assert_eq!(home.fake.state().sent.len(), 10, "挡下的没到上游");
}

#[tokio::test]
async fn another_room_is_not_affected() {
    let home = Home::start(SendLimits::default()).await;
    home.seed_room(ROOM);
    home.seed_room("!other:test");
    for txn in 0..10 {
        home.bot_says(ROOM, &format!("t{txn}")).await;
    }
    let (status, _, body) = home.bot_says("!other:test", "t0").await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn the_same_txn_resend_is_not_counted() {
    let home = Home::start(SendLimits::default()).await;
    home.seed_room(ROOM);
    for _ in 0..2 {
        let (status, _, body) = home.bot_says(ROOM, "t1").await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    for txn in 2..11 {
        let (status, _, body) = home.bot_says(ROOM, &format!("t{txn}")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    // 重发没计数：第 10 条新消息还在桶里，第 11 条新的才限频。
    let (status, _, body) = home.bot_says(ROOM, "t11").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
}

#[tokio::test]
async fn state_events_and_receipts_are_not_counted() {
    let home = Home::start(SendLimits::default()).await;
    home.seed_room(ROOM);
    for txn in 0..9 {
        home.bot_says(ROOM, &format!("t{txn}")).await;
    }
    // 状态事件和回执照常转发（假 Tuwunel 没有这些路由，回显路径），但不数。
    for (method, path, body) in [
        (
            Method::PUT,
            format!("/_matrix/client/v3/rooms/{ROOM}/state/m.room.topic"),
            json!({"topic": "今天吃什么"}),
        ),
        (
            Method::POST,
            format!("/_matrix/client/v3/rooms/{ROOM}/receipt/m.read/$event0"),
            json!({}),
        ),
        (
            Method::PUT,
            format!("/_matrix/client/v3/rooms/{ROOM}/typing/@hermes:test"),
            json!({"typing": true}),
        ),
        (
            Method::PUT,
            "/_matrix/client/v3/sendToDevice/m.room.encrypted/txn1".to_owned(),
            json!({"messages": {}}),
        ),
    ] {
        let (status, _, echoed) = home.bot(method, &path, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{echoed}");
        assert_eq!(echoed["path"], path, "转发到上游了");
    }
    let (status, _, body) = home.bot_says(ROOM, "t9").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _, body) = home.bot_says(ROOM, "t10").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
}
