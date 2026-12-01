use super::common::{bot, harness, start};

/// 同一轮的重试打到链的后一轮：同一对（链、Bot、会话）再来一次返回原层，不重复记轮。
#[test]
fn re_registering_a_session_after_reconnect_is_idempotent() {
    let h = harness();
    let a = bot("app.a", "owner");
    let chain = start(&h, &a, "s-1", "@alex", "$e1").expect("开链").chain;
    h.chains.bind_event("$wake", &chain).expect("绑唤醒");
    let first = start(&h, &a, "s-2", "@alex", "$wake").expect("第二轮");
    let retried = start(&h, &a, "s-2", "@alex", "$wake").expect("重试");
    assert_eq!(retried, first);
    assert_eq!(h.chains.row(&chain).expect("链在").rounds, 2);
}

/// 同一会话同一轮的重复 start（响应丢了重试）幂等重发，不重复记轮。
#[test]
fn a_retried_start_is_idempotent() {
    let h = harness();
    let a = bot("app.a", "owner");
    let grant = start(&h, &a, "s-1", "@alex", "$e1").expect("开链");
    h.chains.bind_event("$wake", &grant.chain).expect("绑唤醒");
    let retried = start(&h, &a, "s-1", "@alex", "$wake").expect("重试");
    assert_eq!(retried, grant);
    assert_eq!(h.chains.row(&grant.chain).expect("链在").rounds, 1);
}
