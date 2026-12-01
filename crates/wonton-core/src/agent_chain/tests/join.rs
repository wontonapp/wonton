use wonton_protocol::{ChainError, ChainLimitKind};

use super::super::ChainLedgerError;
use super::common::{bot, harness, join, start};

/// A、B 互相点名来回（第 8 块）：每一轮都记在同一条链上、沿用各自的层，轮数照加，
/// 到上限那一下 `limit_reached`，事件只出一次。
#[test]
fn ping_pong_wakes_count_toward_the_round_limit() {
    let h = harness();
    let a = bot("app", "alice");
    let b = bot("app", "bob");
    let first = start(&h, &a, "s-a", "peter", "$e1").expect("第一轮开链");
    join(&h, &first.chain, &a, &b, "s-b", "$ev2").expect("A 点名 B");
    for round in 3..=50 {
        let (called, caller, session) = if round % 2 == 1 {
            (&a, &b, "s-a")
        } else {
            (&b, &a, "s-b")
        };
        h.chains.end_session(session);
        let granted = join(
            &h,
            &first.chain,
            caller,
            called,
            session,
            &format!("$ev{round}"),
        )
        .unwrap_or_else(|error| panic!("第 {round} 轮被叫回要接上：{error:?}"));
        assert_eq!(granted.chain, first.chain);
        assert_eq!(granted.layer, 1);
    }
    assert_eq!(h.chains.row(&first.chain).unwrap().rounds, 50);
    h.chains.end_session("s-a");
    let error = join(&h, &first.chain, &b, &a, "s-a", "$ev-next").unwrap_err();
    assert!(
        matches!(
            error,
            ChainLedgerError::Rejected(ChainError::LimitReached {
                kind: ChainLimitKind::Rounds
            })
        ),
        "第 51 轮到轮数上限：{error:?}"
    );
    assert_eq!(h.events.lock().unwrap().len(), 1, "上限事件只出一次");
}

/// 点名不在链上的 Bot：进链、层同点名者，不加层。
#[test]
fn the_mentioned_outsider_joins_at_the_mentioners_layer() {
    let h = harness();
    let a = bot("app", "alice");
    let b = bot("app", "bob");
    let c = bot("app", "carol");
    let chain = start(&h, &a, "s-a", "peter", "$e1").expect("开链").chain;
    join(&h, &chain, &a, &b, "s-b", "$ev-a").expect("A 点名 B");
    let granted = join(&h, &chain, &b, &c, "s-c", "$ev-b").expect("B 点名 C，C 进链");
    assert_eq!(granted.chain, chain);
    assert_eq!(granted.layer, 1, "层同点名者");
    let row = h.chains.row(&chain).unwrap();
    let bots: Vec<(&str, u32)> = row
        .bots
        .iter()
        .map(|entry| (entry.bot.bot.as_str(), entry.layer))
        .collect();
    assert_eq!(bots, vec![("alice", 1), ("bob", 1), ("carol", 1)]);
    assert_eq!(row.user, "peter", "链代表还是开链的人");
}
