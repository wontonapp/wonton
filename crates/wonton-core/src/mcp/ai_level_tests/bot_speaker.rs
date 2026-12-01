//! 说话本身是 Bot 账号：按它那一轮所在链的发起人封顶，不按 Bot 账号（只读），也不按 Bot 的归属人。

use super::*;

/// 说话本身是个 Bot 账号：按它那一轮所在链的发起人封顶，不按 Bot 账号（只读），也不按 Bot 的归属人。
#[tokio::test]
async fn bot_speaker_is_capped_by_the_chain_initiator() {
    let s = notes().await;
    let admin_approves = role(&s, "需管理员批删除", AiLevel::AdminApprovesDeletes, false);
    member(&s, "alice", &admin_approves);
    two_bots(&s, "alice");
    let ledger = attach_ledger(&s);
    let chain = bot_mentioned_by_bot(&ledger, "@alice:test");
    let mut bot2 = with_reported_sender(bot2_caller("alice"), &s, BOT1);
    bot2.chain = Some(chain);
    assert_eq!(bot2.sender, Some(super::TurnSender::Local(BOT1.into())));

    let listed = names(&s, &bot2).await;
    assert!(listed.contains(&ARCHIVE.to_owned()), "{listed:?}");
    let call = s.spawn_as(&bot2, ARCHIVE, json!({"name": "a"}));
    let card = wait_card(&s, Some("alice")).await;
    assert_eq!(card.audience, wonton_protocol::CardAudience::Keeper);
    assert!(
        !card
            .choices
            .iter()
            .any(|choice| choice.answer == wonton_protocol::Answer::AllowWindow),
        "按链的发起人封顶，不按 Bot 的归属人"
    );
    s.answer(&card.id, wonton_protocol::Answer::Reject).unwrap();
    assert!(failed(&call.await.unwrap()));
}

/// 链是家人发起的、Bot 的归属人是主人：按家人的级别，不能借 Bot 升到主人。
#[tokio::test]
async fn bot_speaker_uses_the_initiator_not_the_keeper() {
    let s = notes().await;
    let self_confirms = role(&s, "自己确认", AiLevel::SelfConfirms, false);
    let admin_approves = role(&s, "需管理员批删除", AiLevel::AdminApprovesDeletes, false);
    member(&s, "alice", &self_confirms);
    member(&s, "bob", &admin_approves);
    two_bots(&s, "alice");
    let ledger = attach_ledger(&s);
    let chain = bot_mentioned_by_bot(&ledger, "@bob:test");
    let mut bot2 = with_reported_sender(bot2_caller("alice"), &s, BOT1);
    bot2.chain = Some(chain);
    let listed = names(&s, &bot2).await;
    assert!(listed.contains(&ARCHIVE.to_owned()), "{listed:?}");

    let call = s.spawn_as(&bot2, ARCHIVE, json!({"name": "a"}));
    let card = wait_card(&s, Some("alice")).await;
    assert!(
        !card
            .choices
            .iter()
            .any(|choice| choice.answer == wonton_protocol::Answer::AllowWindow),
        "归属人是主人，但链的发起人只到“删除要管理员批”"
    );
    s.answer(&card.id, wonton_protocol::Answer::Reject).unwrap();
    assert!(failed(&call.await.unwrap()));
}

/// 发起人只读：Bot 的归属人再高也只能只读。
#[tokio::test]
async fn a_read_only_initiator_keeps_the_bot_read_only() {
    let s = notes().await;
    let self_confirms = role(&s, "自己确认", AiLevel::SelfConfirms, false);
    let read_only = role(&s, "只读", AiLevel::ReadOnly, false);
    member(&s, "alice", &self_confirms);
    member(&s, "bob", &read_only);
    two_bots(&s, "alice");
    let ledger = attach_ledger(&s);
    let chain = bot_mentioned_by_bot(&ledger, "@bob:test");
    let mut bot2 = with_reported_sender(bot2_caller("alice"), &s, BOT1);
    bot2.chain = Some(chain);

    let listed = names(&s, &bot2).await;
    assert!(listed.contains(&SEARCH.to_owned()), "{listed:?}");
    assert!(!listed.contains(&ARCHIVE.to_owned()), "{listed:?}");
    let denied = s.call_as(&bot2, ARCHIVE, json!({"name": "a"})).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
}

/// 报的说话人是本机 Bot，但它没有进行中的轮次：按只读。
#[tokio::test]
async fn a_reported_bot_speaker_without_a_chain_is_read_only() {
    let s = notes().await;
    let self_confirms = role(&s, "自己确认", AiLevel::SelfConfirms, false);
    member(&s, "alice", &self_confirms);
    two_bots(&s, "alice");
    attach_ledger(&s);
    let bot2 = with_reported_sender(bot2_caller("alice"), &s, BOT1);
    assert_eq!(bot2.sender, Some(super::TurnSender::Local(BOT1.into())));

    let denied = s.call_as(&bot2, ARCHIVE, json!({"name": "a"})).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
}

/// 没报说话人的接入方：从 Bot2 进行中的轮次取到 Bot1，仍按那轮的链发起人封顶。
#[tokio::test]
async fn an_unreported_bot_speaker_uses_the_turn_chain() {
    let s = notes().await;
    let admin_approves = role(&s, "需管理员批删除", AiLevel::AdminApprovesDeletes, false);
    member(&s, "alice", &admin_approves);
    two_bots(&s, "alice");
    let ledger = attach_ledger(&s);
    bot_mentioned_by_bot(&ledger, "@alice:test");
    let mut bot2 = bot2_caller("alice");
    bot2.sender = super::server::turn_sender(&s.bus, &bot2, None);
    assert_eq!(bot2.sender, Some(super::TurnSender::Local(BOT1.into())));

    let listed = names(&s, &bot2).await;
    assert!(listed.contains(&ARCHIVE.to_owned()), "{listed:?}");
}

/// 同一个说话 Bot 同时在两条链里：按这次调用认下的链算，不按另一条更严的链。
#[tokio::test]
async fn the_calling_chain_wins_over_other_live_turns() {
    let s = notes().await;
    let self_confirms = role(&s, "自己确认", AiLevel::SelfConfirms, false);
    let read_only = role(&s, "只读", AiLevel::ReadOnly, false);
    member(&s, "alice", &self_confirms);
    member(&s, "bob", &read_only);
    two_bots(&s, "alice");
    let ledger = attach_ledger(&s);
    let chain = bot_mentioned_by_bot(&ledger, "@alice:test");
    // Bot1 同时在只读的 bob 那条链里也叫过 Bot2。
    ledger
        .start_turn(
            bot("bot2"),
            report("s-3", BOT1),
            Some(bot("bot1")),
            "@bob:test".into(),
        )
        .unwrap();
    let mut bot2 = with_reported_sender(bot2_caller("alice"), &s, BOT1);
    bot2.chain = Some(chain);
    let listed = names(&s, &bot2).await;
    assert!(listed.contains(&ARCHIVE.to_owned()), "{listed:?}");

    let call = s.spawn_as(&bot2, ARCHIVE, json!({"name": "a"}));
    let card = wait_card(&s, Some("alice")).await;
    assert!(
        card.choices
            .iter()
            .any(|choice| choice.answer == wonton_protocol::Answer::AllowWindow),
        "这次调用在主人的链里，不按另一条只读的链封顶"
    );
    s.answer(&card.id, wonton_protocol::Answer::Reject).unwrap();
    assert!(failed(&call.await.unwrap()));
}
