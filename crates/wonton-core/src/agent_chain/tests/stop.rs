use wonton_protocol::{AgentChainStatus, ChainError};

use super::common::{bot, harness, join, rejected, start};

/// 停链交出链上活的轮次和待答的卡片；之后用这条链的消息开轮、进链都是 `stopped`。
/// 停是幂等的：再停一次不重复交出已经交过的，但停以后才挂上的卡片照样交出去。
#[test]
fn stopping_returns_live_turns_and_pending_cards_then_refuses_everything() {
    let h = harness();
    let (o, b, c) = (
        bot("app.orchestrator", "owner"),
        bot("app.b", "owner"),
        bot("app.c", "owner"),
    );
    let chain = start(&h, &o, "s-o", "@alex", "$e1").expect("开链").chain;
    join(&h, &chain, &o, &b, "s-b", "$wake-b").expect("B 进链");
    join(&h, &chain, &o, &c, "s-c", "$wake-c").expect("C 进链");
    h.chains.end_session("s-c");
    h.chains.bind_card(&chain, "card-pending").expect("绑卡片");
    h.chains.bind_card(&chain, "card-answered").expect("绑卡片");
    h.chains.resolve_card("card-answered").expect("答掉的卡片");
    h.chains.bind_event("$wake-next", &chain).expect("绑唤醒");

    let outcome = h.chains.stop(&chain).expect("停链");
    let turns: Vec<&str> = outcome.turns.iter().map(|s| s.session.as_str()).collect();
    assert_eq!(turns, vec!["s-b", "s-o"], "报了 end 的轮次不用取消");
    assert_eq!(
        outcome.cards,
        vec!["card-pending".to_owned()],
        "答掉的卡片不撤"
    );
    assert_eq!(
        h.chains.row(&chain).expect("链在").status,
        AgentChainStatus::Stopped
    );

    // 停链不摘唤醒标签：之后用这条链的消息开轮拿到 `stopped`，不是静默开新链。
    assert_eq!(
        rejected(&start(&h, &o, "s-next", "@alex", "$wake-next").expect_err("停了的链拒开轮")),
        &ChainError::Stopped
    );
    assert_eq!(
        rejected(&join(&h, &chain, &o, &c, "s-c2", "$wake-c2").expect_err("停了的链拒进链")),
        &ChainError::Stopped
    );
    let again = h.chains.stop(&chain).expect("再停是幂等");
    assert!(again.turns.is_empty(), "停过的轮次不再取消一次");
    assert!(again.cards.is_empty(), "交过的卡片不再交一次");
    // 停和分发撞在一起时，卡片可能晚于停链挂上：再停一次要把它交出去，不能一直等人答。
    h.chains
        .bind_card(&chain, "card-late")
        .expect("停后挂上的卡片");
    let again = h.chains.stop(&chain).expect("停后挂上的卡片再停就交");
    assert_eq!(again.cards, vec!["card-late".to_owned()]);
}
