//! AskAdmin 卡片发给开卡那一刻的管理员并冻结名单：只有名单上的人能答，第一个答复生效。

use super::*;

#[tokio::test]
async fn ask_admin_uninstall_freezes_actual_admins_and_first_answer_wins() {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    journal(&s).await;
    let admin = role(&s, Gate::Deny, true);
    let installer = role(&s, Gate::Allow, false);
    member(&s, "alice", "family", MemberStatus::Joined);
    member(&s, "admin", &admin, MemberStatus::Joined);
    member(&s, "installer", &installer, MemberStatus::Joined);
    member(&s, "inactive", &admin, MemberStatus::Invited);
    let call = s.spawn_as(&keeper("alice"), UNINSTALL, json!({"id": JOURNAL}));
    let pending = card(&s.bus, None).await;
    let confirmations = s.bus.confirmations();
    assert_eq!(pending.audience, CardAudience::Admins);
    assert_eq!(confirmations.may_answer(&pending.id, None), Some(true));
    assert_eq!(
        confirmations.may_answer(&pending.id, Some("admin")),
        Some(true)
    );
    for person in ["alice", "installer", "inactive", "unknown"] {
        assert_eq!(
            confirmations.may_answer(&pending.id, Some(person)),
            Some(false)
        );
        assert!(confirmations.list(Some(person)).0.is_empty());
    }
    assert_eq!(confirmations.list(Some("admin")).0[0].id, pending.id);
    assert_eq!(
        confirmations.recipient(&pending.id),
        None,
        "single-recipient API fails closed"
    );
    s.members.set_role("alice", &admin).unwrap();
    s.members.set_role("admin", "friend").unwrap();
    assert_eq!(
        confirmations.may_answer(&pending.id, Some("alice")),
        Some(false)
    );
    assert_eq!(
        confirmations.may_answer(&pending.id, Some("admin")),
        Some(true)
    );
    s.bus
        .answer_card(&pending.id, Answer::Approve, None, "admin")
        .unwrap();
    assert_eq!(
        s.bus
            .answer_card(&pending.id, Answer::Reject, None, "owner"),
        Err(AnswerError::AlreadyAnswered)
    );
    assert!(!failed(&call.await.unwrap()));
    assert!(!has_journal(&s));
    let finished = confirmations.list(Some("admin")).1;
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].id, pending.id);
    assert_eq!(finished[0].answered_by.as_deref(), Some("admin"));
    assert_eq!(confirmations.list(None).1[0].id, pending.id);
    assert!(confirmations.list(Some("alice")).1.is_empty());
}

#[tokio::test]
async fn an_ask_admin_keeper_who_is_already_an_admin_can_answer() {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    journal(&s).await;
    let admin = role(&s, Gate::AskAdmin, true);
    member(&s, "alice", &admin, MemberStatus::Joined);
    let call = s.spawn_as(&keeper("alice"), UNINSTALL, json!({"id": JOURNAL}));
    let pending = card(&s.bus, Some("alice")).await;
    assert_eq!(pending.audience, CardAudience::Admins);
    assert_eq!(
        s.bus.confirmations().may_answer(&pending.id, Some("alice")),
        Some(true)
    );
    s.bus
        .answer_card(&pending.id, Answer::Approve, None, "alice")
        .unwrap();
    assert!(!failed(&call.await.unwrap()));
    assert!(!has_journal(&s));
}

#[tokio::test]
async fn ask_admin_rejection_and_expiry_do_not_uninstall() {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    journal(&s).await;
    member(&s, "alice", "family", MemberStatus::Joined);
    let alice = keeper("alice");
    let rejected = s.spawn_as(&alice, UNINSTALL, json!({"id": JOURNAL}));
    let pending = card(&s.bus, None).await;
    s.answer(&pending.id, Answer::Reject).unwrap();
    assert_eq!(
        failure_kind(&rejected.await.unwrap()),
        Some("owner_rejected")
    );
    assert!(has_journal(&s));

    let expiring = s.spawn_as(&alice, UNINSTALL, json!({"id": JOURNAL}));
    let pending = card(&s.bus, None).await;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(61)).await;
    let result = expiring.await.unwrap();
    tokio::time::resume();
    assert_eq!(failure_kind(&result), Some("confirmation_expired"));
    assert!(has_journal(&s));
    assert_eq!(
        s.bus.confirmations().card(&pending.id).unwrap().state,
        ConfirmationState::Expired
    );
}
