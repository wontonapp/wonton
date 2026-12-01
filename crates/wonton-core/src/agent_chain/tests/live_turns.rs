use super::common::{bot, harness, start};

/// 人联邦线 #353：进行中的轮次列出链、会话和说话人；报了 end、链被停、别人的轮次都不列。
#[test]
fn live_turns_list_only_running_rounds_of_that_bot() {
    use super::LiveTurn;

    let h = harness();
    let a = bot("app.a", "owner");
    let b = bot("app.b", "owner");
    let grant = start(&h, &a, "s-1", "@alex", "$e1").expect("开链");
    assert_eq!(
        h.chains.live_turns(&a),
        vec![LiveTurn {
            chain: grant.chain.clone(),
            session: "s-1".into(),
            sender: "@alex".into(),
        }]
    );
    assert!(h.chains.live_turns(&b).is_empty(), "别的 Bot 没有轮次");

    // 同一会话的下一轮还是活的，说话人也跟着换。
    h.chains.end_session("s-1");
    assert!(h.chains.live_turns(&a).is_empty(), "报了 end 不再列");
    start(&h, &a, "s-1", "@bob", "$e2").expect("下一句");
    let turns = h.chains.live_turns(&a);
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].sender, "@bob");

    // 停链后不再列（会话也不活了）。
    h.chains.stop(&turns[0].chain).expect("停链");
    assert!(h.chains.live_turns(&a).is_empty());
}
