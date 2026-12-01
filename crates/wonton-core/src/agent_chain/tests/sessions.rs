use super::super::ChainLedgerError;
use super::common::{bot, harness, start};

/// 同一会话的下一句话（没绑唤醒标签）开新链；上一轮没报 end 就报下一轮是调用方的错。
#[test]
fn a_sessions_next_sentence_opens_a_new_chain() {
    let h = harness();
    let a = bot("app.a", "owner");
    let first = start(&h, &a, "s-1", "@alex", "$e1").expect("开链");
    let second = start(&h, &a, "s-1", "@alex", "$e2").expect_err("上一轮还没结束");
    assert!(matches!(second, ChainLedgerError::Invalid(_)));
    h.chains.end_session("s-1");
    let next = start(&h, &a, "s-1", "@alex", "$e2").expect("下一句话开新链");
    assert_ne!(next.chain, first.chain);
}
