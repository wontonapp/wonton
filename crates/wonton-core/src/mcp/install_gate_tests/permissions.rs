//! 改权限按门闸分卡：Deny 直接拒，AskAdmin 问管理员，Allow 才问 keeper；放松和收紧都照此。

use super::*;

#[tokio::test]
async fn permission_changes_obey_deny_admin_and_keeper_gates_even_when_relaxed() {
    let s = setup_optional().await;
    let id = PluginId::parse("app.example.notes").unwrap();
    member(&s, "alice", "friend", MemberStatus::Joined);
    let alice = keeper("alice");
    let args =
        |enabled| json!({"id": id.as_str(), "permission": "docker.socket", "enabled": enabled});
    s.manager
        .tool_policy()
        .set_allow_all(alice.id.as_str(), true)
        .unwrap();
    let denied = s.call_as(&alice, SET_PERMISSION, args(true)).await;
    assert_eq!(failure_kind(&denied), Some("permission_denied"));
    assert!(
        s.manager
            .record_for_test(&id)
            .unwrap()
            .enabled_permissions
            .is_empty()
    );
    assert_eq!(s.bus.confirmations().revision(), 0);
    s.members.set_role("alice", "family").unwrap();
    let enable = s.spawn_as(&alice, SET_PERMISSION, args(true));
    let pending = card(&s.bus, None).await;
    assert_eq!(pending.audience, CardAudience::Admins);
    assert_eq!(
        s.bus.confirmations().may_answer(&pending.id, Some("alice")),
        Some(false)
    );
    s.answer(&pending.id, Answer::Approve).unwrap();
    assert!(!failed(&enable.await.unwrap()));
    assert_eq!(
        s.manager
            .record_for_test(&id)
            .unwrap()
            .enabled_permissions
            .len(),
        1
    );
    let allow = role(&s, Gate::Allow, false);
    s.members.set_role("alice", &allow).unwrap();
    let disable = s.spawn_as(&alice, SET_PERMISSION, args(false));
    let pending = card(&s.bus, Some("alice")).await;
    assert_eq!(pending.audience, CardAudience::Keeper);
    assert_eq!(
        s.manager
            .record_for_test(&id)
            .unwrap()
            .enabled_permissions
            .len(),
        1
    );
    s.answer(&pending.id, Answer::Approve).unwrap();
    assert!(!failed(&disable.await.unwrap()));
    assert!(
        s.manager
            .record_for_test(&id)
            .unwrap()
            .enabled_permissions
            .is_empty()
    );
}
