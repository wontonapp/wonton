//! 名单与卡片：陌生人直接拒绝，家人发卡片、批准才入队，放宽只对同一个收件人。

use super::*;

/// 收件人是陌生人：工具报错，不发卡片，不入队。
#[tokio::test]
async fn a_stranger_is_refused_without_a_card() {
    let send = send_setup().await;
    let result = send
        .s
        .call_as(
            &send.caller,
            TOOL,
            json!({"recipient": "stranger", "body": "在吗"}),
        )
        .await;
    assert!(failed(&result));
    assert_eq!(failure_kind(&result).as_deref(), Some("permission_denied"));
    assert!(send.s.cards.posted.lock().unwrap().is_empty(), "不发卡片");
    assert!(
        send.chains.outbox().next(&bot_ref()).await.is_none(),
        "不入队"
    );
}

/// Bot 调 send_message(妈妈, …)：主人收到卡片（收件人和全文都在），批准后出箱一项。
#[tokio::test]
async fn a_family_send_asks_the_keeper_and_enqueues_on_approval() {
    let send = send_setup().await;
    send.s.members.invite(member("mom", "妈妈")).unwrap();
    let call = send.s.spawn_as(
        &send.caller,
        TOOL,
        json!({"recipient": "mom", "body": "周末回来吗"}),
    );
    let card = send.s.cards.wait_for(1).await;
    assert_eq!(
        card.category,
        Some(ConfirmationCategory::SendMessage {
            recipient: "mom".into(),
            body: "周末回来吗".into(),
        })
    );
    assert_eq!(card.lines[0].text, "周末回来吗", "全文在卡片上");
    send.s.answer(&card.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");
    assert_eq!(confirmation_of(&result).as_deref(), Some("card"));
    let item = send.chains.outbox().next(&bot_ref()).await.unwrap();
    assert_eq!(
        item.kind,
        wonton_protocol::OutboxKind::Message {
            recipient: "mom".into(),
            body: "周末回来吗".into(),
        }
    );
    assert!(matches!(
        send.s.bus.confirmations().card(&card.id).map(|c| c.state),
        Some(ConfirmationState::Succeeded { .. })
    ));
}

/// 拒绝 → 不入队，卡片如实显示已拒绝。
#[tokio::test]
async fn a_rejection_does_not_enqueue() {
    let send = send_setup().await;
    send.s.members.invite(member("mom", "妈妈")).unwrap();
    let call = send.s.spawn_as(
        &send.caller,
        TOOL,
        json!({"recipient": "mom", "body": "周末回来吗"}),
    );
    let card = send.s.cards.wait_for(1).await;
    send.s.answer(&card.id, Answer::Reject).unwrap();
    let result = call.await.unwrap();
    assert!(failed(&result));
    assert_eq!(failure_kind(&result).as_deref(), Some("owner_rejected"));
    assert!(send.chains.outbox().next(&bot_ref()).await.is_none());
    assert!(matches!(
        send.s.bus.confirmations().card(&card.id).map(|c| c.state),
        Some(ConfirmationState::Rejected)
    ));
}

/// 主人对妈妈放宽后，第二条不发卡片直接入队；对别的收件人照旧发卡片。
#[tokio::test]
async fn the_window_relaxes_only_the_same_recipient() {
    let send = send_setup().await;
    send.s.members.invite(member("mom", "妈妈")).unwrap();
    send.s.members.invite(member("dad", "爸爸")).unwrap();
    let mut caller = chain_caller(&send, "sess-1", "@owner:wonton.localhost");
    // 请求头和会话头都没有时，从这个 Bot 进行中的轮次取说话人。
    caller.sender = None;
    caller.session = None;
    caller.chain = None;
    caller.sender = crate::mcp::server::turn_sender(&send.s.bus, &caller, None);
    let first = send
        .s
        .spawn_as(&caller, TOOL, json!({"recipient": "mom", "body": "第一条"}));
    let card = send.s.cards.wait_for(1).await;
    send.s.answer(&card.id, Answer::AllowWindow).unwrap();
    assert!(!failed(&first.await.unwrap()));
    // 第一条还压在队列里（没人取走）：先核对它。取走没回报的项会一直重发，
    // 核对完回报结清，下面的轮询才轮得到第二条。
    let first = send.chains.outbox().next(&bot_ref()).await.unwrap();
    assert_eq!(
        first.kind,
        wonton_protocol::OutboxKind::Message {
            recipient: "mom".into(),
            body: "第一条".into(),
        }
    );
    send.chains
        .outbox()
        .receipt(&wonton_protocol::OutboxReceipt {
            id: first.id,
            result: wonton_protocol::OutboxResult::Sent {
                event_id: "$e1".into(),
            },
        })
        .then_some(())
        .unwrap();

    // 同一个收件人：时段生效，不发卡片直接入队。
    let second = send
        .s
        .call_as(&caller, TOOL, json!({"recipient": "mom", "body": "第二条"}))
        .await;
    assert!(!failed(&second), "{second:?}");
    assert_eq!(
        confirmation_of(&second).as_deref(),
        Some("window"),
        "结果是先前批准的时段"
    );
    assert_eq!(send.s.cards.posted.lock().unwrap().len(), 1, "没发新卡片");
    let item = send.chains.outbox().next(&bot_ref()).await.unwrap();
    assert_eq!(
        item.kind,
        wonton_protocol::OutboxKind::Message {
            recipient: "mom".into(),
            body: "第二条".into(),
        }
    );
    send.chains
        .outbox()
        .receipt(&wonton_protocol::OutboxReceipt {
            id: item.id,
            result: wonton_protocol::OutboxResult::Sent {
                event_id: "$e2".into(),
            },
        })
        .then_some(())
        .unwrap();

    // 换个收件人：时段不覆盖，照样发卡片。
    let third = send
        .s
        .spawn_as(&caller, TOOL, json!({"recipient": "dad", "body": "第三条"}));
    let card = send.s.cards.wait_for(2).await;
    assert_eq!(
        card.category,
        Some(ConfirmationCategory::SendMessage {
            recipient: "dad".into(),
            body: "第三条".into(),
        })
    );
    send.s.answer(&card.id, Answer::Reject).unwrap();
    assert!(failed(&third.await.unwrap()));
}
