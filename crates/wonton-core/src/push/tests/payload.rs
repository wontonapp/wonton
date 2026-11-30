//! 密文的形状：正文只留开头、太长的名字先丢、附件只带类型和文件名。

use super::common::*;

/// 长正文只放开头 120 个字符，标记已截断；加密后的请求仍在 4 KB 以内。
#[tokio::test]
async fn a_long_body_is_cut_and_marked_truncated() {
    let home = Home::start().await;
    let long = "今晚的会议改到八点，".repeat(60);
    let notice = notification_with(
        &home.pushkey,
        "m.room.message",
        json!({"msgtype": "m.text", "body": long}),
    );
    home.push.notify(&notice).await.unwrap();

    let received = home.service.take();
    let plaintext = decrypt(&received[0].body);
    let body = plaintext.body.unwrap();
    assert_eq!(body.chars().count(), MAX_BODY_CHARS);
    assert!(long.starts_with(body.as_str()));
    assert!(plaintext.truncated);
    assert_eq!(plaintext.msgtype, Some(PushMessageType::Text));
    assert!(received[0].body.len() <= 4_096);
    assert!(!contains(&received[0].body, &body));
}

/// 房间名和发送者显示名太长时先丢它们，正文和固定字段留着，密文仍在 4 KB 以内。
#[tokio::test]
async fn oversized_names_are_dropped_before_the_body() {
    let home = Home::start().await;
    let mut notice = notification(&home.pushkey);
    notice.room_name = Some("房".repeat(4_000));
    notice.sender_display_name = Some("名".repeat(4_000));
    home.push.notify(&notice).await.unwrap();

    let received = home.service.take();
    let plaintext = decrypt(&received[0].body);
    assert_eq!(plaintext.room_name, None);
    assert_eq!(plaintext.sender_display_name, None);
    assert_eq!(plaintext.body.as_deref(), Some(SECRET_BODY));
    assert!(!plaintext.truncated, "正文没动过");
    assert!(received[0].body.len() <= 4_096);
}

/// 附件只带类型和文件名，不带 URL 和缩略图。
#[tokio::test]
async fn an_attachment_push_carries_the_type_and_file_name_only() {
    let home = Home::start().await;
    let notice = notification_with(
        &home.pushkey,
        "m.room.message",
        json!({
            "msgtype": "m.image", "body": "猫.jpg", "filename": "猫.jpg",
            "url": "mxc://wonton.localhost/abc", "info": {"w": 10, "h": 10},
        }),
    );
    home.push.notify(&notice).await.unwrap();

    let received = home.service.take();
    let plaintext = decrypt(&received[0].body);
    assert_eq!(plaintext.msgtype, Some(PushMessageType::Image));
    assert_eq!(plaintext.body.as_deref(), Some("猫.jpg"));
    assert!(!contains(&received[0].body, "mxc://"));
    assert!(!contains(&received[0].body, "猫.jpg"));
}
