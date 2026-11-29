//! 管理应用的门闸：Deny 直接拒，放任放行才问主人，非活跃、角色缺失或未知的 keeper 一律拒。

use super::*;

#[tokio::test]
async fn denied_uninstall_has_no_card_or_mutation_then_allow_asks_and_deletes() {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    journal(&s).await;
    member(&s, "alice", "friend", MemberStatus::Joined);
    let alice = keeper("alice");
    let args = json!({"id": JOURNAL, "delete_data": true});
    let denied = s.call_as(&alice, UNINSTALL, args.clone()).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
    assert!(has_journal(&s));
    assert_eq!(s.bus.confirmations().revision(), 0);
    assert!(s.cards.posted.lock().unwrap().is_empty());

    let allow = role(&s, Gate::Allow, false);
    s.members.set_role("alice", &allow).unwrap();
    s.manager
        .tool_policy()
        .set_allow_all(alice.id.as_str(), true)
        .unwrap();
    let call = s.spawn_as(&alice, UNINSTALL, args);
    let pending = card(&s.bus, Some("alice")).await;
    assert_eq!(pending.audience, CardAudience::Keeper);
    assert!(s.bus.confirmations().list(None).0.is_empty());
    assert!(has_journal(&s));
    s.answer(&pending.id, Answer::Approve).unwrap();
    assert!(!failed(&call.await.unwrap()));
    assert!(!has_journal(&s));
    assert_eq!(s.bus.confirmations().list(Some("alice")).1.len(), 1);
}

#[tokio::test]
async fn inactive_missing_and_unknown_keepers_cannot_manage_apps() {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    journal(&s).await;
    for (username, status, role_id) in [
        ("invited", MemberStatus::Invited, "admin"),
        ("removed", MemberStatus::Removed, "admin"),
        ("unknown-role", MemberStatus::Joined, "missing"),
    ] {
        member(&s, username, role_id, status);
    }
    let unknown = role(&s, Gate::Other, false);
    member(&s, "unknown-gate", &unknown, MemberStatus::Joined);
    for username in [
        "invited",
        "removed",
        "unknown-role",
        "unknown-gate",
        "missing",
    ] {
        let caller = keeper(username);
        for (tool, args) in [
            (UNINSTALL, json!({"id": JOURNAL})),
            (INSTALL, json!({"id": "app.example.drive"})),
            (INSTALL, json!({"dir": "unread"})),
            (
                SET_PERMISSION,
                json!({"id": JOURNAL, "permission": "docker.socket", "enabled": true}),
            ),
        ] {
            let denied = s.call_as(&caller, tool, args).await;
            assert_eq!(failure_kind(&denied), Some("permission_denied"));
        }
    }
    let unknown = Caller::for_bot(
        s.caller.id.clone(),
        None,
        "unknown".into(),
        BotKeeper::Other,
    );
    let denied = s.call_as(&unknown, UNINSTALL, json!({"id": JOURNAL})).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
    assert!(has_journal(&s));
    assert_eq!(s.bus.confirmations().revision(), 0);
    assert!(s.cards.posted.lock().unwrap().is_empty());
}
