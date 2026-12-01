use serde::de::DeserializeOwned;
use serde_json::json;

use super::budget::{CHANNEL_LIMIT, JSON_ENVELOPE, RFC8291_OVERHEAD};
use super::*;
use crate::{Action, PushAction};

/// 测试用的认证密钥原文。
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

/// 契约：推送的操作、状态和通知都能经 JSON 往返；认证密钥不随 `Debug` 进日志。
#[test]
fn push_types_round_trip_and_hide_the_auth_secret() {
    let endpoint = PushEndpoint {
        url: "https://ntfy.example/upAbC123?up=1".into(),
        p256dh: "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4".into(),
        auth: SecretString::new(AUTH),
    };
    let actions = [
        Action::Push {
            action: PushAction::SetPushEndpoint {
                endpoint: endpoint.clone(),
            },
        },
        Action::Push {
            action: PushAction::PushUnavailable {
                message: "没有装 UnifiedPush 分发器".into(),
            },
        },
        Action::Push {
            action: PushAction::SetPushMethod {
                method: PushMethod::UnifiedPush,
            },
        },
    ];
    for action in &actions {
        assert_eq!(&round_trip(action), action);
    }
    assert!(
        !format!("{actions:?}").contains(AUTH),
        "操作的 Debug 漏了认证密钥"
    );
    for status in [
        PushStatus::NoEndpoint,
        PushStatus::Registered,
        PushStatus::Failed {
            reason: ChatFailure::TransportUnavailable,
            message: "连不上家里的服务器".into(),
        },
    ] {
        assert_eq!(round_trip(&status), status);
    }
    let notification = PushNotification {
        server_id: Some("a1".into()),
        room_id: "!bot:home.example".into(),
        event_id: "$reply".into(),
        sender: Some("Hermes".into()),
        room_name: None,
        content: PushContent::Unavailable {
            reason: ChatFailure::NotReady,
            message: "还没收到这条消息的房间密钥".into(),
        },
        category: NotificationCategory::Confirmation,
        confirmation: Some(PushConfirmation {
            id: "card".into(),
            expires_at_ms: 1_793_000_000_000,
            origin: Some(crate::ConfirmationOrigin {
                room_id: "!bot:home.example".into(),
                thread_id: None,
            }),
            choices: vec![
                crate::CardChoice {
                    answer: crate::Answer::Approve,
                    label: "允许".into(),
                    choice_id: Some("go".into()),
                },
                crate::CardChoice {
                    answer: crate::Answer::Reject,
                    label: "拒绝".into(),
                    choice_id: None,
                },
            ],
        }),
        contact_request: None,
        thread_root: None,
        hidden: false,
        lock_screen_private: true,
        unread_total: 3,
    };
    assert_eq!(round_trip(&notification), notification);
    // 字段都是后加的：老核心的推送里没有时按“显示内容、没有按钮、未读数 0”读。
    let mut without = serde_json::to_value(&notification).unwrap();
    without
        .as_object_mut()
        .unwrap()
        .remove("lock_screen_private");
    without.as_object_mut().unwrap().remove("unread_total");
    without["confirmation"]
        .as_object_mut()
        .unwrap()
        .remove("choices");
    let read: PushNotification = serde_json::from_value(without).unwrap();
    assert!(!read.lock_screen_private);
    assert_eq!(read.unread_total, 0);
    assert!(read.confirmation.unwrap().choices.is_empty());
}

fn round_trip<T: Serialize + DeserializeOwned>(value: &T) -> T {
    serde_json::from_str(&serde_json::to_string(value).unwrap()).unwrap()
}

/// 最窄的渠道是套进 APNs/FCM 的 JSON、密文再 base64（ADR-0118 §2）：4 KB 外限、base64 涨三分之一、
/// RFC 8291 的头部和认证标签。明文预算按这些反推，留出 aps 等外层字段的位置后必须放得下。
#[test]
fn the_body_budget_fits_the_narrowest_channel() {
    let ciphertext = MAX_PLAINTEXT_BYTES + RFC8291_OVERHEAD;
    assert!(ciphertext.div_ceil(3) * 4 + JSON_ENVELOPE <= CHANNEL_LIMIT);
    const { assert!(MAX_PLAINTEXT_BYTES == 2 * 1024) };
    // UnifiedPush 直接把密文当请求体：1–4096 字节，明文上限 3993。
    assert!(ciphertext <= CHANNEL_LIMIT);
}

#[test]
fn a_body_longer_than_the_budget_is_cut_without_an_ellipsis() {
    let mut payload = message(Some("快".repeat(3_000)), PushMessageType::Text);
    // 房间 ID 不能丢，挤占预算；正文是唯一能让步的字段。
    payload.room_id = format!("!{}:example.org", "r".repeat(1_800));
    let encoded = payload.encode();
    assert!(encoded.len() <= MAX_PLAINTEXT_BYTES, "{}", encoded.len());
    assert!(payload.truncated);
    let body = payload.body.as_ref().unwrap();
    assert!(body.chars().count() < MAX_BODY_CHARS);
    assert!(!body.ends_with('…') && !body.ends_with("..."), "{body}");
    // UTF-8 边界切开也还是合法的正文。
    assert!(body.chars().all(|c| c == '快'));
}

#[test]
fn newlines_become_spaces_and_the_body_stops_at_120_chars() {
    let mut payload = message(
        Some(format!("{}\n{}", "第一行".repeat(50), "第二行".repeat(50))),
        PushMessageType::Text,
    );
    let encoded = payload.encode();
    assert!(encoded.len() <= MAX_PLAINTEXT_BYTES);
    let body = payload.body.as_ref().unwrap();
    assert_eq!(body.chars().count(), MAX_BODY_CHARS);
    assert!(!body.contains('\n'));
    assert!(payload.truncated);
}

/// 附件消息的正文是文件名，类型在 `msgtype` 里，不带 URL 和缩略图。
#[test]
fn an_attachment_carries_its_type_and_file_name_only() {
    let mut payload = message(Some("猫.jpg".into()), PushMessageType::Image);
    let encoded = payload.encode();
    let value: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(value["msgtype"], "image");
    assert_eq!(value["body"], "猫.jpg");
    assert!(value.get("url").is_none());
    assert!(value.get("thumbnail").is_none());
}

/// 还放不下时先丢房间名、再丢发送者显示名；`server`、`room_id`、`event_id`、`sender` 一定留着。
#[test]
fn oversized_names_are_dropped_before_the_body() {
    let mut payload = message(Some("短句".into()), PushMessageType::Text);
    payload.room_name = Some("房".repeat(4_000));
    payload.sender_display_name = Some("名".repeat(4_000));
    let encoded = payload.encode();
    assert!(encoded.len() <= MAX_PLAINTEXT_BYTES, "{}", encoded.len());
    assert!(payload.room_name.is_none(), "先丢房间名");
    assert!(payload.sender_display_name.is_none(), "再丢发送者显示名");
    assert_eq!(payload.body.as_deref(), Some("短句"), "正文留着");
    assert_eq!(payload.sender.as_deref(), Some("@a:example.org"));
    assert_eq!(payload.room_id, "!r:example.org");
    assert_eq!(payload.event_id, "$e");
    assert!(!payload.truncated, "正文没动过");
}

/// 契约：字段名固定，没有的可选字段不出现；`truncated` 只在真截断时出现。
#[test]
fn a_wake_only_payload_has_neither_body_nor_msgtype() {
    let mut payload = message(None, PushMessageType::Other);
    payload.msgtype = None;
    let value: serde_json::Value = serde_json::from_slice(&payload.encode()).unwrap();
    assert_eq!(
        value,
        json!({
            "server": "server-endpoint-id",
            "room_id": "!r:example.org",
            "event_id": "$e",
            "sender": "@a:example.org",
            "sender_display_name": "Alice",
            "room_name": "家里",
            "prio": "high",
        })
    );
    let mut with = message(Some("你好".into()), PushMessageType::Text);
    let value: serde_json::Value = serde_json::from_slice(&with.encode()).unwrap();
    assert_eq!(value["body"], "你好");
    assert_eq!(value["msgtype"], "text");
    assert!(value.get("truncated").is_none());
}

/// 不认识的类型落 `Other`。
/// 旁聊里的消息带上话题根：手机点通知直接进旁聊，预览也只补在旁聊里。
#[test]
fn a_side_chat_message_carries_its_root() {
    let mut payload = message(Some("在旁聊里".into()), PushMessageType::Text);
    payload.thread_root = Some("$root".into());
    let encoded = serde_json::to_value(&payload).unwrap();
    assert_eq!(encoded["thread_root"], "$root");
    assert!(
        serde_json::to_value(message(None, PushMessageType::Text))
            .unwrap()
            .get("thread_root")
            .is_none()
    );
}

#[test]
fn unknown_message_types_fall_to_other() {
    assert_eq!(
        serde_json::to_value(PushMessageType::Other).unwrap(),
        "other"
    );
}

fn message(body: Option<String>, msgtype: PushMessageType) -> DevicePayload {
    DevicePayload {
        server: "server-endpoint-id".into(),
        room_id: "!r:example.org".into(),
        event_id: "$e".into(),
        sender: Some("@a:example.org".into()),
        sender_display_name: Some("Alice".into()),
        room_name: Some("家里".into()),
        prio: Some("high".into()),
        body,
        msgtype: Some(msgtype),
        truncated: false,
        thread_root: None,
        contact_request: None,
    }
}
