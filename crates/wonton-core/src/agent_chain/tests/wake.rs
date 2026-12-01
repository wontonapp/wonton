use wonton_protocol::{ChainError, ChainRefusal};

use super::super::ChainLedgerError;
use super::common::{bot, harness, rejected, start, start_as};

/// 同一会话同一轮的重复 start（响应丢了重试）幂等重发，不重复记轮。
#[test]
fn wake_labels_survive_an_end_but_not_a_stop() {
    let h = harness();
    let a = bot("app.a", "owner");
    let done = start(&h, &a, "s-1", "@alex", "$e1").expect("开链").chain;
    h.chains.bind_event("$wake", &done).expect("绑唤醒");
    h.chains.end_session("s-1");
    let again = start(&h, &a, "s-2", "@alex", "$wake").expect("点名把链叫回来");
    assert_eq!(again.chain, done);

    h.chains.stop(&done).expect("停链");
    assert_eq!(
        rejected(&start(&h, &a, "s-3", "@alex", "$wake").expect_err("停了的链拒开轮")),
        &ChainError::Stopped
    );
}

/// 唤醒标签只登记链上 Bot 的消息（第 8 块）：标签在而点名者不在链上是调用方的错，如实报。
#[test]
fn a_wake_hit_without_the_mentioner_on_the_chain_is_refused() {
    let h = harness();
    let a = bot("app", "alice");
    let b = bot("app", "bob");
    let chain = start(&h, &a, "s-a", "peter", "$e1").expect("开链").chain;
    h.chains.bind_event("$ev-x", &chain).unwrap();
    let error = start_as(&h, &b, "s-b", "@bot-bob:test", "$ev-x", None, "peter").unwrap_err();
    assert!(
        matches!(
            error,
            ChainLedgerError::Rejected(ChainError::InvalidInput {
                refusal: ChainRefusal::Other
            })
        ),
        "点名者不在链上：{error:?}"
    );
    // 被拒的轮不开工也不记轮数。
    assert_eq!(h.chains.row(&chain).unwrap().rounds, 1);
}
