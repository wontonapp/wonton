//! 冷启动时通知回答只用本机记下的槽位，不落到当前选中的服务器。

use super::*;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn cold_notification_answers_use_local_slots_and_never_fall_back_to_selected_server() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let a = Home::start(&[phone.device_id()]).await;
    let b = Home::start(&[phone.device_id()]).await;
    phone.connect(&a);
    wait_connected(&phone).await;
    let card = json!({"id": "cold", "state": {"type": "pending"}, "title": "confirm", "lines": [],
        "choices": [{"answer": "approve", "label": "allow"}], "expires_at_ms": now_ms() + 600_000});
    a.set_confirmations(vec![card.clone()], vec![]);
    b.set_confirmations(vec![card], vec![]);
    phone
        .dispatch(Action::Home {
            action: wonton_protocol::HomeAction::AddServer,
        })
        .unwrap();
    phone.connect(&b);
    wait_connected(&phone).await;
    drop(phone);
    let phone = Phone::open(dir.path());
    phone
        .answer_push_confirmation(
            Some("1".into()),
            "cold".into(),
            wonton_client::Answer::Approve,
            None,
        )
        .await
        .unwrap();
    assert_eq!(a.confirmation_answers().len(), 1);
    assert!(b.confirmation_answers().is_empty());
    phone
        .dispatch(Action::Home {
            action: wonton_protocol::HomeAction::RemoveServer { id: "1".into() },
        })
        .unwrap();
    for server in [None, Some("1".to_owned()), Some(b.server_id())] {
        let result = phone
            .answer_push_confirmation(server, "cold".into(), wonton_client::Answer::Approve, None)
            .await;
        assert!(matches!(result, Err(CoreError::NotReady { .. })));
    }
    assert!(b.confirmation_answers().is_empty());
}
