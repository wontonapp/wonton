//! “等你确认”的等待：算在发起调用的 Bot 身上并唤醒长轮询，超时或断开就清掉，卡片发不出去就不留等待。

use super::*;

#[tokio::test]
async fn acp_confirmation_waits_belong_to_the_caller_and_wake_long_polls() {
    let h = Home::start(Duration::from_secs(60)).await;
    let initial = h.report(None).await;
    let asked = h.ask();
    let card = h.cards.wait_for(1).await;
    assert_eq!(card.plugin_id, None);
    let waiting = h.report(Some(initial.rev)).await;
    assert_eq!(
        (waiting.bots[0].waiting, waiting.bots[0].tool_calls),
        (1, 0)
    );
    assert!(waiting.rev > initial.rev);
    let pending = h.report(Some(waiting.rev));
    tokio::pin!(pending);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), pending.as_mut())
            .await
            .is_err()
    );
    h.gateway
        .mcp
        .as_ref()
        .unwrap()
        .bus
        .answer_card(&card.id, Answer::Approve, Some("once"), "owner")
        .unwrap();
    let answered = tokio::time::timeout(Duration::from_secs(2), pending)
        .await
        .unwrap();
    assert_eq!(
        (answered.bots[0].waiting, answered.bots[0].tool_calls),
        (0, 0)
    );
    assert!(answered.rev > waiting.rev);
    assert_eq!(asked.await.unwrap().status(), StatusCode::OK);
}

#[tokio::test]
async fn expiry_and_acp_disconnect_clear_waiting_and_wake_pollers() {
    let h = Home::start(Duration::from_millis(300)).await;
    let asked = h.ask();
    h.cards.wait_for(1).await;
    let waiting = h.report(None).await;
    assert_eq!(waiting.bots[0].waiting, 1);
    let expired = tokio::time::timeout(Duration::from_secs(2), h.report(Some(waiting.rev)))
        .await
        .unwrap();
    assert_eq!(expired.bots[0].waiting, 0);
    assert!(expired.rev > waiting.rev);
    assert_eq!(asked.await.unwrap().status(), StatusCode::OK);
    let asked = h.ask();
    h.cards.wait_for(2).await;
    let waiting = h.report(None).await;
    assert_eq!(waiting.bots[0].waiting, 1);
    asked.abort();
    let _ = asked.await;
    let withdrawn = tokio::time::timeout(Duration::from_secs(2), h.report(Some(waiting.rev)))
        .await
        .unwrap();
    assert_eq!(withdrawn.bots[0].waiting, 0);
    assert!(withdrawn.rev > waiting.rev);
}

#[tokio::test]
async fn unsent_confirmation_cards_do_not_leave_the_bot_waiting() {
    let h = Home::start(Duration::from_secs(60)).await;
    h.cards
        .broken
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let before = h.report(None).await;
    assert_eq!(
        h.ask().await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let after = h.report(None).await;
    assert_eq!((after.bots[0].waiting, after.bots[0].tool_calls), (0, 0));
    assert!(after.rev > before.rev);
}
