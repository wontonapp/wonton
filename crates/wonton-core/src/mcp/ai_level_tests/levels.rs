//! 各角色级别本身：只读只列只读工具，会改的按级别发卡片，删除分给管理员。

use super::*;

#[tokio::test]
async fn read_only_private_bot_lists_only_read_tools_and_rejects_writes() {
    let s = notes().await;
    let read_only = role(&s, "只读", AiLevel::ReadOnly, false);
    member(&s, "alice", &read_only);
    let alice = alice_speaking();

    let listed = names(&s, &alice).await;
    assert!(listed.contains(&SEARCH.to_owned()), "{listed:?}");
    assert!(!listed.contains(&ARCHIVE.to_owned()), "{listed:?}");
    assert!(!listed.contains(&DELETE.to_owned()), "{listed:?}");

    let read = s.call_as(&alice, SEARCH, json!({"name": "a"})).await;
    assert_eq!(text(&read), "找到 a.txt");
    let denied = s.call_as(&alice, ARCHIVE, json!({"name": "a"})).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
    assert!(s.cards.posted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn admin_approves_deletes_routes_mutations_and_deletes_differently() {
    let s = notes().await;
    let admin_approves = role(&s, "需管理员批删除", AiLevel::AdminApprovesDeletes, false);
    member(&s, "alice", &admin_approves);
    let alice = alice_speaking();

    let archive_call = s.spawn_as(&alice, ARCHIVE, json!({"name": "archive"}));
    let archive_card = wait_card(&s, Some("alice")).await;
    assert_eq!(archive_card.audience, wonton_protocol::CardAudience::Keeper);
    assert_eq!(
        s.bus.confirmations().recipient(&archive_card.id),
        Some(Some("alice".into()))
    );
    assert!(
        !archive_card
            .choices
            .iter()
            .any(|choice| { choice.answer == wonton_protocol::Answer::AllowWindow })
    );
    s.answer(&archive_card.id, wonton_protocol::Answer::Reject)
        .unwrap();
    assert!(failed(&archive_call.await.unwrap()));

    let delete_call = s.spawn_as(&alice, DELETE, json!({"name": "delete"}));
    let delete_card = wait_card(&s, None).await;
    assert_eq!(delete_card.audience, wonton_protocol::CardAudience::Admins);
    assert_eq!(s.bus.confirmations().recipient(&delete_card.id), None);
    s.answer(&delete_card.id, wonton_protocol::Answer::Reject)
        .unwrap();
    assert!(failed(&delete_call.await.unwrap()));
}

#[tokio::test]
async fn self_confirms_unannotated_delete_is_a_keeper_card_with_window() {
    let s = notes().await;
    let self_confirms = role(&s, "自己确认", AiLevel::SelfConfirms, false);
    member(&s, "alice", &self_confirms);
    let alice = alice_speaking();

    let call = s.spawn_as(&alice, DELETE, json!({"name": "delete"}));
    let card = wait_card(&s, Some("alice")).await;
    assert_eq!(card.audience, wonton_protocol::CardAudience::Keeper);
    assert!(
        card.choices
            .iter()
            .any(|choice| choice.answer == wonton_protocol::Answer::AllowWindow)
    );
    s.answer(&card.id, wonton_protocol::Answer::Reject).unwrap();
    assert!(failed(&call.await.unwrap()));
}
