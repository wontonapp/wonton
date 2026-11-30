//! 有表单的卡片留给 App 回答；被拒的答案在 App 里标出来。

use super::*;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn notification_actions_refuse_forms_and_report_refused_answers_in_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    home.fail_login_tokens(usize::MAX);
    phone.connect(&home);
    wait_connected(&phone).await;
    let card = json!({"id": "form", "state": {"type": "pending"}, "title": "settings", "lines": [],
        "choices": [{"answer": "approve", "label": "allow"}], "expires_at_ms": now_ms() + 600_000,
        "settings": {"fields": []}});
    // 有表单的卡片必须在 App 处理，即使字段列表为空也不能在通知批准。
    home.set_confirmations(vec![card], vec![]);
    let result = phone
        .answer_push_confirmation(
            Some("1".into()),
            "form".into(),
            wonton_client::Answer::Approve,
            None,
        )
        .await;
    assert!(result.is_err());
    assert!(home.confirmation_answers().is_empty());
    home.set_confirmations(
        vec![
            json!({"id": "refused", "state": {"type": "pending"}, "title": "confirm", "lines": [],
        "choices": [{"answer": "approve", "label": "allow"}], "expires_at_ms": now_ms() + 600_000}),
        ],
        vec![],
    );
    home.reply_to_next_answer(
        409,
        json!({"error": {"kind": "already_answered", "message": "answered"}}),
    );
    let result = phone
        .answer_push_confirmation(
            Some("1".into()),
            "refused".into(),
            wonton_client::Answer::Approve,
            None,
        )
        .await;
    assert!(matches!(result, Err(CoreError::InvalidInput { .. })));
    let subscription = phone.subscribe_confirmations();
    tokio::time::timeout(WAIT, async {
        loop {
            let view = subscription.next().await.unwrap();
            if view
                .pending
                .iter()
                .any(|card| card.card.id == "refused" && card.problem.is_some())
            {
                break;
            }
        }
    })
    .await
    .unwrap();
}
