//! 说话人怎么认：共享 Bot 按进行中轮次里最低的级别，请求头压过 Bot 默认，认不出就只读。

use super::*;

#[tokio::test]
async fn live_shared_bot_turns_use_the_lowest_sender_level() {
    let s = notes().await;
    let read_only = role(&s, "只读", AiLevel::ReadOnly, true);
    let self_confirms = role(&s, "自己确认", AiLevel::SelfConfirms, true);
    member(&s, "alice", &read_only);
    member(&s, "bob", &self_confirms);
    let shared = caller("household", BotKeeper::Household);
    let bot = BotRef {
        plugin_id: AGENT.into(),
        bot: "household".into(),
    };
    let ledger = attach_ledger(&s);
    start_turn(&ledger, &bot, "@alice:test", "alice-turn");
    start_turn(&ledger, &bot, "@bob:test", "bob-turn");

    let listed = names(&s, &shared).await;
    assert!(listed.contains(&SEARCH.to_owned()), "{listed:?}");
    assert!(!listed.contains(&ARCHIVE.to_owned()), "{listed:?}");
    let denied = s.call_as(&shared, ARCHIVE, json!({"name": "a"})).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
    assert!(s.cards.posted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn sender_header_beats_the_bot_default() {
    let s = notes().await;
    let read_only = role(&s, "只读", AiLevel::ReadOnly, true);
    let self_confirms = role(&s, "自己确认", AiLevel::SelfConfirms, true);
    member(&s, "alice", &read_only);
    member(&s, "bob", &self_confirms);
    let mut shared = caller("household", BotKeeper::Household);
    shared.sender = Some(super::TurnSender::Local("@alice:test".into()));

    let listed = names(&s, &shared).await;
    assert!(listed.contains(&SEARCH.to_owned()), "{listed:?}");
    assert!(!listed.contains(&ARCHIVE.to_owned()), "{listed:?}");
}

#[tokio::test]
async fn unknown_sender_is_read_only() {
    let s = notes().await;
    let self_confirms = role(&s, "自己确认", AiLevel::SelfConfirms, true);
    member(&s, "bob", &self_confirms);
    let mut shared = caller("household", BotKeeper::Household);
    shared.sender = Some(super::TurnSender::Unknown);

    let listed = names(&s, &shared).await;
    assert!(listed.contains(&SEARCH.to_owned()), "{listed:?}");
    assert!(!listed.contains(&ARCHIVE.to_owned()), "{listed:?}");

    // 说话人报出来了、只是认不出：说明写级别不够，不写“没说替谁办事”。
    let denied = s.call_as(&shared, ARCHIVE, json!({"name": "a"})).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
    let why = text(&denied);
    assert!(why.contains("级别是只读"), "{why}");
    assert!(!why.contains("没说替谁办事"), "{why}");
}

#[tokio::test]
async fn unresolvable_keeper_or_sender_is_strictest() {
    let s = notes().await;
    // 归属人查不到：直接构造的调用方不说替谁办事，先被缺说话人的只读兜住，`person_ai` 认不出人那条分支不再单独到这里。
    let unknown = caller(
        "unknown-bot",
        BotKeeper::User {
            username: "nobody".into(),
        },
    );
    let denied = s.call_as(&unknown, ARCHIVE, json!({"name": "a"})).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
    assert_eq!(s.bus.ai_cap(&unknown), AiLevel::ReadOnly);

    // 说话人认得出是这个 Bot 的轮次、但人查不到：按最严，不按最松。
    let shared = caller("household", BotKeeper::Household);
    let bot = BotRef {
        plugin_id: AGENT.into(),
        bot: "household".into(),
    };
    let ledger = attach_ledger(&s);
    start_turn(&ledger, &bot, "@nobody:test", "unknown-turn");
    let denied = s.call_as(&shared, ARCHIVE, json!({"name": "b"})).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
}
