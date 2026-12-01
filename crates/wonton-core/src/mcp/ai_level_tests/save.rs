//! 存文件：会写只是读不到原文件，卡片按删除发管理员。

use super::*;

#[tokio::test]
async fn admin_approves_deletes_save_file_card_goes_to_admins() {
    let (s, fixture, outbox) = save_setup().await;
    fs::write(outbox.join("a.mp3"), "A").unwrap();
    let admin_approves = role(&s, "需管理员批删除", AiLevel::AdminApprovesDeletes, false);
    member(&s, "alice", &admin_approves);
    let alice = alice_speaking();
    let call = s.spawn_as(&alice, SAVE, json!({"files": ["a.mp3"], "share": "music"}));
    let card = wait_card(&s, None).await;
    assert_eq!(card.audience, wonton_protocol::CardAudience::Admins);
    assert_eq!(s.bus.confirmations().recipient(&card.id), None);
    s.answer(&card.id, wonton_protocol::Answer::Reject).unwrap();
    assert!(failed(&call.await.unwrap()));
    assert!(outbox.join("a.mp3").exists());
    assert!(!fixture.shares_dir.join("music/a.mp3").exists());
}
