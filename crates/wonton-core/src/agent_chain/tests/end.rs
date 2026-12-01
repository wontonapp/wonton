use wonton_protocol::AgentChainStatus;

use super::common::{bot, harness, start};

/// 最后一轮报 End 链就记成 `Ended`、从列表下去；再报一次 End 是空操作。
#[test]
fn the_last_end_finishes_the_chain_and_a_second_end_is_a_no_op() {
    let h = harness();
    let a = bot("app.a", "owner");
    let chain = start(&h, &a, "s-1", "@alex", "$e1").expect("开链").chain;
    h.chains.bind_event("$wake", &chain).expect("绑唤醒");
    h.chains.end_session("s-1");
    assert_eq!(
        h.chains.row(&chain).expect("链在").status,
        AgentChainStatus::Ended
    );
    assert!(h.chains.view().chains.is_empty());

    h.chains.end_session("s-1");
    assert_eq!(
        h.chains.row(&chain).expect("链在").status,
        AgentChainStatus::Ended
    );
    assert_eq!(h.chains.row(&chain).expect("链在").rounds, 1);
}
