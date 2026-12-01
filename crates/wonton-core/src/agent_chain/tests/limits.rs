use wonton_protocol::{AgentChainStatus, ChainError, ChainLimitKind, ChainLimits};

use super::super::ChainLedgerError;
use super::common::{bot, harness, harness_with, rejected, start, start_as};

/// 第 51 轮到轮数上限，"用到上限"只发一次；再给一份后第 51 轮通过，第 101 轮再到上限。
#[test]
fn rounds_stop_at_the_limit_and_a_new_grant_reopens_it() {
    let h = harness();
    let a = bot("app.a", "owner");
    let chain = start(&h, &a, "s-1", "@alex", "$e1").expect("开链").chain;
    // 每一轮带上一条链上消息的事件 ID（第 6/8 块登记），同一段对话的各轮续在同一条链上。
    for round in 2..=50u32 {
        let event = format!("$wake-{round}");
        h.chains.bind_event(&event, &chain).expect("绑唤醒");
        start(&h, &a, &format!("s-{round}"), "@alex", &event).expect("开轮");
    }
    assert_eq!(h.chains.row(&chain).expect("链在").rounds, 50);

    h.chains.bind_event("$wake-51", &chain).expect("绑唤醒");
    let fifty_first = start(&h, &a, "s-51", "@alex", "$wake-51").expect_err("第 51 轮要拒");
    assert_eq!(
        rejected(&fifty_first),
        &ChainError::LimitReached {
            kind: ChainLimitKind::Rounds
        }
    );
    assert_eq!(
        h.chains.row(&chain).expect("链在").status,
        AgentChainStatus::LimitReached
    );
    assert_eq!(h.chains.session_chain("s-51"), None, "被拒的轮不登记会话");
    // 同一个触发事件再试还是拒，"用到上限"不再发。
    let retry = start(&h, &a, "s-51-retry", "@alex", "$wake-51").expect_err("还在上限上");
    assert_eq!(
        rejected(&retry),
        &ChainError::LimitReached {
            kind: ChainLimitKind::Rounds
        }
    );
    assert_eq!(h.events.lock().expect("事件锁").len(), 1);

    h.chains.grant_another(&chain).expect("再给一份");
    assert_eq!(
        h.chains.row(&chain).expect("链在").status,
        AgentChainStatus::Running
    );
    start(&h, &a, "s-51", "@alex", "$wake-51").expect("第 51 轮通过");
    for round in 52..=100u32 {
        let event = format!("$wake-{round}");
        h.chains.bind_event(&event, &chain).expect("绑唤醒");
        start(&h, &a, &format!("s-{round}"), "@alex", &event).expect("开轮");
    }
    h.chains.bind_event("$wake-101", &chain).expect("绑唤醒");
    let hundred_first = start(&h, &a, "s-101", "@alex", "$wake-101").expect_err("第 101 轮要拒");
    assert_eq!(
        rejected(&hundred_first),
        &ChainError::LimitReached {
            kind: ChainLimitKind::Rounds
        }
    );
    assert_eq!(h.events.lock().expect("事件锁").len(), 2, "再到上限是新的");
}

/// "再给一份"只在 `limit_reached` 上有效。
#[test]
fn another_grant_requires_a_limit_reached_chain() {
    let h = harness_with(ChainLimits {
        max_rounds: 1,
        ..ChainLimits::default()
    });
    let a = bot("app.a", "owner");
    let chain = start(&h, &a, "s-1", "@alex", "$e1").expect("开链").chain;
    assert!(matches!(
        h.chains.grant_another(&chain),
        Err(ChainLedgerError::NotAtLimit { .. })
    ));
    h.chains.bind_event("$again", &chain).expect("绑唤醒");
    start(&h, &a, "s-2", "@alex", "$again").expect_err("到上限");
    h.chains.grant_another(&chain).expect("再给一份");
    assert!(matches!(
        h.chains.grant_another(&chain),
        Err(ChainLedgerError::NotAtLimit { .. })
    ));
}

/// 检查顺序固定：已停、到上限都先于“点名者不在链上”。
#[test]
fn checks_fire_in_the_fixed_order() {
    let h = harness_with(ChainLimits {
        max_rounds: 1,
        ..ChainLimits::default()
    });
    let (a, b) = (bot("app.a", "owner"), bot("app.b", "owner"));
    let first = start(&h, &a, "s-1", "@alex", "$e1").expect("开链").chain;
    h.chains.stop(&first).expect("停链");
    h.chains.bind_event("$late", &first).expect("绑唤醒");
    assert_eq!(
        rejected(
            &start_as(&h, &b, "s-2", "@bot-x", "$late", None, "@alex").expect_err("停了的链先拒")
        ),
        &ChainError::Stopped,
        "已停先于点名者检查"
    );

    let second = start(&h, &a, "s-3", "@alex", "$e2").expect("开链").chain;
    h.chains.bind_event("$again", &second).expect("绑唤醒");
    start(&h, &a, "s-4", "@alex", "$again").expect_err("第 2 轮到上限");
    h.chains.bind_event("$late2", &second).expect("绑唤醒");
    assert_eq!(
        rejected(
            &start_as(&h, &b, "s-5", "@bot-x", "$late2", None, "@alex").expect_err("到上限先拒")
        ),
        &ChainError::LimitReached {
            kind: ChainLimitKind::Rounds
        },
        "到上限先于点名者检查"
    );
}
