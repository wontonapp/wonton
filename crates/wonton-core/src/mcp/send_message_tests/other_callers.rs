//! 链不是归属人发起的：好友在群里让 Bot 发，每条都问，时段不放行。

use super::*;

/// 链不是归属人发起的（好友在群里让 Bot 发）：每条都问，时段不放行。
#[tokio::test]
async fn a_chain_started_by_someone_else_asks_every_time() {
    let send = send_setup().await;
    send.s.members.invite(member("mom", "妈妈")).unwrap();
    let caller = chain_caller(&send, "sess-1", "@bob:other.example");
    let first = send
        .s
        .spawn_as(&caller, TOOL, json!({"recipient": "mom", "body": "第一条"}));
    let card = send.s.cards.wait_for(1).await;
    send.s.answer(&card.id, Answer::AllowWindow).unwrap();
    assert!(!failed(&first.await.unwrap()));

    let second = send
        .s
        .spawn_as(&caller, TOOL, json!({"recipient": "mom", "body": "第二条"}));
    let card = send.s.cards.wait_for(2).await;
    assert_eq!(
        card.category,
        Some(ConfirmationCategory::SendMessage {
            recipient: "mom".into(),
            body: "第二条".into(),
        })
    );
    send.s.answer(&card.id, Answer::Reject).unwrap();
    assert!(failed(&second.await.unwrap()));
    // 队里只有第一条：第二条没入队。取走的那条回报结清后，再轮询才拿不到东西
    // （取走没回报的项按重发设计会一遍遍交出来）。
    let only = send.chains.outbox().next(&bot_ref()).await.unwrap();
    assert_eq!(
        only.kind,
        wonton_protocol::OutboxKind::Message {
            recipient: "mom".into(),
            body: "第一条".into(),
        },
        "批准入队的只有第一条"
    );
    send.chains
        .outbox()
        .receipt(&wonton_protocol::OutboxReceipt {
            id: only.id,
            result: wonton_protocol::OutboxResult::Sent {
                event_id: "$e1".into(),
            },
        })
        .then_some(())
        .unwrap();
    assert!(send.chains.outbox().next(&bot_ref()).await.is_none());
}
