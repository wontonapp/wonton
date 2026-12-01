//! 停链撤回正在问的卡片；调用头报了那一轮就以它为准，不按说话人猜。

use super::*;

/// 主人停掉这一轮：卡片认在链上，链一停就撤回，等着的工具调用如实结束（ADR-0061 第 10 节）。
///
/// 工具的调用头里没有这一轮（插件没认出身份）：卡片按这个 Bot 最近活着的那一轮认链。
/// 同一个人前面那一轮还开着（另一台设备），卡片要认在后的这一轮上，不能落到前一轮。
#[tokio::test]
async fn stopping_the_chain_withdraws_the_asking_card() {
    let send = send_setup().await;
    send.s.members.invite(member("mom", "妈妈")).unwrap();
    let earlier = chain_caller(&send, "sess-earlier", "@owner:wonton.localhost");
    let earlier_chain = earlier.chain.clone().unwrap();

    let mut caller = chain_caller(&send, "sess-owner", "@owner:wonton.localhost");
    let chain = caller.chain.clone().unwrap();
    caller.chain = None;
    caller.session = None;

    let asking = send.s.spawn_as(
        &caller,
        TOOL,
        json!({"recipient": "mom", "body": "停了再说"}),
    );
    let card = send.s.cards.wait_for(1).await;
    send.s.bus.stop_chain(&chain).await.unwrap();

    let result = tokio::time::timeout(Duration::from_secs(5), asking)
        .await
        .expect("停链以后等着的那次调用没结束（卡片没撤回）")
        .unwrap();
    assert!(failed(&result));
    assert_eq!(failure_kind(&result).as_deref(), Some("chain_stopped"));
    let state = send.s.bus.confirmations().card(&card.id).unwrap().state;
    assert!(
        matches!(state, ConfirmationState::Failed { .. }),
        "卡片撤回成结果：{state:?}"
    );
    // 停下的是后开的那条，前一轮还在跑：卡片没落到前一轮上。
    assert_eq!(
        send.chains.ledger().row(&earlier_chain).unwrap().status,
        AgentChainStatus::Running
    );
}

/// 同一个人开着两轮（两台设备）：光按说话人分不开，调用头报的那一轮说了算。
#[tokio::test]
async fn a_call_header_picks_its_own_turn_among_two() {
    let send = send_setup().await;
    send.s.members.invite(member("mom", "妈妈")).unwrap();
    // 调用头指的是先开的那一轮：按时间挑会挑错，头说了算。
    let mut caller = chain_caller(&send, "sess-this", "@owner:wonton.localhost");
    let chain = caller.chain.clone().unwrap();
    let other = chain_caller(&send, "sess-other", "@owner:wonton.localhost");
    let other_chain = other.chain.clone().unwrap();
    caller.chain = None;
    caller.session = None;
    let (from_header, session) = session_header_chain(&send, &caller, "sess-this");
    caller.chain = Some(from_header);
    caller.session = Some(session);

    let asking = send.s.spawn_as(
        &caller,
        TOOL,
        json!({"recipient": "mom", "body": "停了再说"}),
    );
    let card = send.s.cards.wait_for(1).await;
    send.s.bus.stop_chain(&chain).await.unwrap();

    let result = asking.await.unwrap();
    assert!(failed(&result));
    assert_eq!(failure_kind(&result).as_deref(), Some("chain_stopped"));
    assert!(matches!(
        send.s.bus.confirmations().card(&card.id).unwrap().state,
        ConfirmationState::Failed { .. }
    ));
    assert_eq!(
        send.chains.ledger().row(&other_chain).unwrap().status,
        AgentChainStatus::Running
    );
}
