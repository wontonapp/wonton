use wonton_protocol::AgentChainStatus;

use super::common::{bot, harness, start};

/// 两条链同时用同一个 Bot：计数互不影响。
#[test]
fn two_chains_through_the_same_bot_keep_separate_counts() {
    let h = harness();
    let x = bot("app.x", "owner");
    let one = start(&h, &x, "s-1", "@alex", "$e1").expect("开链").chain;
    let two = start(&h, &x, "s-2", "@sam", "$e2").expect("开链").chain;
    assert_ne!(one, two);
    h.chains.bind_event("$wake", &one).expect("绑唤醒");
    start(&h, &x, "s-1b", "@alex", "$wake").expect("续链一");

    assert_eq!(h.chains.row(&one).expect("链在").rounds, 2);
    assert_eq!(h.chains.row(&two).expect("链在").rounds, 1);
    // 结束一条链的一轮只算它自己：另一条链那轮还在跑，不受影响。
    h.chains.end_session("s-2");
    assert_eq!(
        h.chains.row(&two).expect("链在").status,
        AgentChainStatus::Ended
    );
    assert_eq!(
        h.chains.row(&one).expect("链在").status,
        AgentChainStatus::Running
    );
}
