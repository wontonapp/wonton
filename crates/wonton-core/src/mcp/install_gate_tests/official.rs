//! 官方目录的安装交给管理员确认，而不是 keeper 自己。

use super::*;

#[tokio::test]
async fn official_install_asks_admins_instead_of_the_keeper() {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    member(&s, "alice", "family", MemberStatus::Joined);
    member(&s, "admin", "admin", MemberStatus::Joined);
    let call = s.spawn_as(&keeper("alice"), INSTALL, json!({"id": JOURNAL}));
    let pending = card(&s.bus, Some("admin")).await;
    assert_eq!(pending.audience, CardAudience::Admins);
    assert!(!has_journal(&s));
    assert!(s.bus.confirmations().list(Some("alice")).0.is_empty());
    s.answer(&pending.id, Answer::Approve).unwrap();
    assert!(!failed(&call.await.unwrap()));
    assert!(has_journal(&s));
}
