//! 主面板的确认卡片跟着链走：停链撤回；链还开着时批准照常钉上、回查不误撤。

use super::*;

/// 钉页卡片认在这一轮的链上：停链撤回它，等着的那次调用拿到 `chain_stopped`，之后再答不再钉。
#[tokio::test]
async fn stopping_the_chain_withdraws_the_main_pin_card() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let chain = start_turn(&s, &b, "sess-pin");
    let mut caller = b.caller.clone();
    caller.chain = Some(chain.clone());
    let mut call = s.spawn_as(
        &caller,
        "wonton__pin_page",
        pin_args("app.example.notes", "/one", "main"),
    );
    let card = wait_for_card(&s, &mut call).await;
    let stop = s.bus.stop_chain(&chain).await.unwrap();
    assert!(
        stop.cards.contains(&card),
        "钉页卡片要绑在链上：{:?}",
        stop.cards
    );
    let result = tokio::time::timeout(Duration::from_secs(5), call)
        .await
        .expect("停链以后钉页调用没结束（卡片没撤回）")
        .unwrap();
    assert_eq!(
        result.meta.as_ref().unwrap().0["app.wonton/failure"],
        "chain_stopped"
    );
    assert!(matches!(
        s.bus.confirmations().card(&card).unwrap().state,
        ConfirmationState::Failed { .. }
    ));
    let record = s.bus.plugins.store().pins().load(&b.id).unwrap();
    assert!(record.bots["hermes"].pins.is_empty(), "撤回了就不该钉上");
    assert!(!record.bots["hermes"].main_consent);
    assert!(matches!(
        s.bus.confirmations().answer(&card, Answer::Approve, None),
        Err(AnswerError::AlreadyAnswered)
    ));
}

/// 卡片绑在链上不影响回答：链还开着时批准照常钉上，之后的回查不误撤。
#[tokio::test]
async fn an_approved_main_pin_with_the_chain_alive_is_saved() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let chain = start_turn(&s, &b, "sess-pin-ok");
    let mut caller = b.caller.clone();
    caller.chain = Some(chain.clone());
    let mut call = s.spawn_as(
        &caller,
        "wonton__pin_page",
        pin_args("app.example.notes", "/one", "main"),
    );
    let card = wait_for_card(&s, &mut call).await;
    s.bus
        .confirmations()
        .answer(&card, Answer::Approve, None)
        .unwrap();
    let result = call.await.unwrap();
    assert!(!result.is_error.unwrap_or(false), "{result:?}");
    let record = s.bus.plugins.store().pins().load(&b.id).unwrap();
    assert!(record.bots["hermes"].main_consent);
    assert_eq!(record.bots["hermes"].pins.len(), 1);
    assert_eq!(
        s.bus.agent_chains().unwrap().ledger().status(&chain),
        Some(AgentChainStatus::Running)
    );
}
