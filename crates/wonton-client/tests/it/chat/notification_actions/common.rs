//! 通知动作测试共用的夹具：等 composer 视图、认待发和拒绝、准备草稿和附件。

use super::*;

pub(crate) async fn assert_answer_failures(
    phone: &Phone,
    home: &Home,
    server_id: Option<String>,
    expires: u64,
) {
    // 核心回 500：调用方拿到错误（通知上写“没答上”），不假装成功。
    home.set_confirmations(
        vec![json!({
            "id": "windows",
            "state": {"type": "pending"},
            "title": "Hermes 想放行一小时",
            "lines": [],
            "choices": [{"answer": "approve", "label": "允许"}],
            "expires_at_ms": expires,
        })],
        vec![],
    );
    home.reply_to_next_answer(500, json!({"error": "服务内部错误"}));
    let failed = phone
        .answer_push_confirmation(
            server_id.clone(),
            "windows".to_owned(),
            wonton_client::Answer::Approve,
            None,
        )
        .await;
    assert!(
        matches!(failed, Err(CoreError::Upstream { .. })),
        "失败要报出来：{failed:?}"
    );

    home.reply_to_next_answer(
        403,
        json!({"error": {"kind": "forbidden", "message": "not allowed"}}),
    );
    let refused = phone
        .answer_push_confirmation(
            server_id.clone(),
            "windows".into(),
            wonton_client::Answer::Approve,
            None,
        )
        .await;
    assert!(matches!(refused, Err(CoreError::Unauthorized { .. })));
    let missing = phone
        .answer_push_confirmation(None, "install".into(), wonton_client::Answer::Approve, None)
        .await;
    assert!(matches!(missing, Err(CoreError::NotReady { .. })));
}

pub(crate) async fn assert_thread_notification_reply(
    phone: &Phone,
    target: &TimelineTarget,
    original_id: &wonton_matrix::EventId,
    bot_room: &wonton_matrix::ChatRoom,
) {
    phone
        .reply_to_push(
            Some("1".into()),
            target.room_id.clone(),
            Some(original_id.to_string()),
            None,
            "旁聊回复".into(),
        )
        .await
        .unwrap();
    let threaded = bot_receives(bot_room, "Bot 收到旁聊通知回复", |message| {
        (message.body == MessageBody::Text("旁聊回复".into())).then(|| message.clone())
    })
    .await;
    assert_eq!(threaded.thread_root.as_deref(), Some(original_id));
}

pub(crate) async fn assert_notification_draft(phone: &Phone, target: &TimelineTarget) {
    assert_eq!(
        phone.draft(target.clone()).await.unwrap().unwrap().body,
        "还没写完的草稿"
    );
}

pub(crate) async fn prepare_notification_composer(
    phone: &Phone,
    target: &TimelineTarget,
) -> String {
    phone
        .add_image_attachment(target.clone(), notification_photo("先发.png"))
        .unwrap();
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::SendComposer {
                target: target.clone(),
                body: String::new(),
                reply_to: None,
                mentions: vec![],
            },
        })
        .unwrap();
    notification_composer(phone, target, 1).await;
    let tray_id = phone
        .add_image_attachment(target.clone(), notification_photo("留在输入框.png"))
        .unwrap();
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::SetDraft {
                target: target.clone(),
                body: "还没写完的草稿".into(),
                reply_to: None,
            },
        })
        .unwrap();
    wait_for_saved_draft(phone, target.clone()).await;
    tray_id
}

pub(crate) fn notification_photo(filename: &str) -> ImageUpload {
    ImageUpload {
        filename: filename.into(),
        mime_type: "image/png".into(),
        data: vec![0xA5; 1024],
        width: None,
        height: None,
        thumbnail: None,
    }
}

pub(crate) async fn notification_composer(
    phone: &Phone,
    target: &TimelineTarget,
    outgoing_count: usize,
) -> ComposerViewModel {
    let subscription = phone.subscribe_composer(target.clone()).unwrap();
    tokio::time::timeout(WAIT, async {
        loop {
            let view = subscription.next().await.expect("附件区订阅仍有效");
            if view.outgoing.len() == outgoing_count {
                return view;
            }
        }
    })
    .await
    .expect("待发队列达到预期数量")
}

pub(crate) fn assert_notification_pending(view: &ComposerViewModel, tray_id: &str) {
    assert_eq!(view.attachments.len(), 1);
    assert_eq!(view.attachments[0].id, tray_id);
    assert_eq!(view.outgoing[0].attachments.len(), 1);
    let reply = &view.outgoing[1];
    assert_eq!(reply.body, "现在就下来");
    assert!(reply.attachments.is_empty());
    assert!(matches!(reply.state, SendState::Sending { .. }));
}

pub(crate) async fn assert_notification_rejections(
    phone: &Phone,
    target: &TimelineTarget,
    original_id: &str,
) {
    let mismatched = phone
        .reply_to_push(
            Some("1".into()),
            target.room_id.clone(),
            Some("$wrong:example.org".into()),
            Some(original_id.into()),
            "不能错发".into(),
        )
        .await;
    assert!(matches!(mismatched, Err(CoreError::InvalidInput { .. })));
    let blank = phone
        .reply_to_push(
            Some("1".into()),
            target.room_id.clone(),
            None,
            Some(original_id.into()),
            "  ".into(),
        )
        .await;
    assert!(matches!(blank, Err(CoreError::InvalidInput { .. })));
}

pub(crate) async fn wait_for_saved_draft(phone: &Phone, target: wonton_protocol::TimelineTarget) {
    tokio::time::timeout(WAIT, async {
        loop {
            if phone
                .draft(target.clone())
                .await
                .unwrap()
                .is_some_and(|draft| draft.body == "还没写完的草稿")
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

pub(crate) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}
