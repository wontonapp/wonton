//! 通知上的按钮直接回答卡片；答案到不了核心时把错误报出来。

use super::*;

/// 无表单的卡片推送带按钮，通知上的“允许”能回答（ADR-0101 §1）：回答走核心的回答路径，核心收不到时
/// 调用方拿到错误，通知上要写得出原因。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn a_notification_button_answers_the_card_and_reports_failures() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    home.fail_login_tokens(usize::MAX);
    phone.connect(&home);
    wait_connected(&phone).await;

    let expires = now_ms() + 600_000;
    home.set_confirmations(
        vec![json!({
            "id": "install",
            "state": {"type": "pending"},
            "title": "Hermes 想安装 Grafana",
            "lines": [],
            "choices": [
                {"answer": "approve", "label": "安装"},
                {"answer": "reject", "label": "不装"},
            ],
            "expires_at_ms": expires,
        })],
        vec![],
    );
    let payload = json!({
        "server": home.server_id(),
        "confirmation": {"id": "install", "title": "Hermes 想安装 Grafana", "expires_at_ms": expires},
    })
    .to_string()
    .into_bytes();
    let notification = phone
        .resolve_push(payload)
        .await
        .expect("推送内容是对的")
        .expect("在等回答的卡片要通知");
    let confirmation = notification.confirmation.expect("带卡片");
    let labels: Vec<_> = confirmation
        .choices
        .iter()
        .map(|choice| choice.label.as_str())
        .collect();
    assert_eq!(labels, ["安装", "不装"], "通知上照着卡片给按钮");

    home.hold_answers(true);
    let answering = phone.answer_push_confirmation(
        notification.server_id.clone(),
        "install".into(),
        wonton_client::Answer::Approve,
        None,
    );
    tokio::pin!(answering);
    // 同一 future 已推进到 Sending，但核心没回：调用不能提前宣称成功。
    let views = phone.subscribe_confirmations();
    let wait_sending = async {
        loop {
            let view = views.next().await.unwrap();
            if view
                .pending
                .iter()
                .any(|card| card.card.id == "install" && card.sending.is_some())
            {
                break;
            }
        }
    };
    tokio::select! {
        result = &mut answering => panic!("returned before server accepted: {result:?}"),
        () = wait_sending => {}
    }
    let duplicate = phone
        .answer_push_confirmation(
            notification.server_id.clone(),
            "install".into(),
            wonton_client::Answer::Approve,
            None,
        )
        .await;
    assert!(matches!(duplicate, Err(CoreError::NotReady { .. })));
    home.hold_answers(false);
    answering.await.expect("核心收下了");
    let answers = home.confirmation_answers();
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].0, "install");
    assert_eq!(answers[0].1["answer"], "approve");

    assert_answer_failures(&phone, &home, notification.server_id, expires).await;
}
