//! 目录包不能借安静升级路径免问：更新要管理员确认，拒绝则回滚，批准才落盘。

use super::*;

#[tokio::test]
async fn ask_admin_directory_updates_cannot_take_the_quiet_upgrade_path() {
    let b = bench().await;
    let id = "app.agent.hello";
    let (services, manifest) = plain(id, "0.1.0", "");
    b.write_package("hello", services, &manifest);
    let allow = role(&b.s, Gate::Allow, false);
    member(&b.s, "alice", &allow, MemberStatus::Joined);
    let alice = keeper("alice");
    let first = b.s.spawn_as(&alice, INSTALL, json!({"dir": "hello"}));
    let pending = card(&b.s.bus, Some("alice")).await;
    b.s.answer(&pending.id, Answer::Approve).unwrap();
    assert!(!failed(&first.await.unwrap()));
    let id = PluginId::parse(id).unwrap();
    let original = b.s.manager.record_for_test(&id).unwrap();
    b.s.members.set_role("alice", "family").unwrap();
    b.write("hello", "index.html", "<h1>updated</h1>");
    let update = b.s.spawn_as(&alice, INSTALL, json!({"dir": "hello"}));
    let pending = card(&b.s.bus, None).await;
    assert_eq!(pending.audience, CardAudience::Admins);
    assert_eq!(
        b.s.manager.record_for_test(&id).unwrap().files,
        original.files
    );
    b.s.answer(&pending.id, Answer::Reject).unwrap();
    assert_eq!(failure_kind(&update.await.unwrap()), Some("owner_rejected"));
    assert_eq!(
        b.s.manager.record_for_test(&id).unwrap().files,
        original.files
    );
    let update = b.s.spawn_as(&alice, INSTALL, json!({"dir": "hello"}));
    let pending = card(&b.s.bus, None).await;
    b.s.answer(&pending.id, Answer::Approve).unwrap();
    assert!(!failed(&update.await.unwrap()));
    assert_ne!(
        b.s.manager.record_for_test(&id).unwrap().files,
        original.files
    );
}

#[tokio::test]
async fn highest_directory_install_keeps_both_admin_cards() {
    let b = bench().await;
    let id = "app.agent.highest";
    let (services, manifest) = plain_root(id, "0.1.0");
    b.write_package("highest", services, &manifest);
    member(&b.s, "alice", "family", MemberStatus::Joined);
    member(&b.s, "admin", "admin", MemberStatus::Joined);
    let call =
        b.s.spawn_as(&keeper("alice"), INSTALL, json!({"dir": "highest"}));
    let first = card(&b.s.bus, Some("admin")).await;
    assert_eq!(first.audience, CardAudience::Admins);
    b.s.members.set_role("alice", "admin").unwrap();
    b.s.members.set_role("admin", "friend").unwrap();
    b.s.answer(&first.id, Answer::Approve).unwrap();
    let second = card(&b.s.bus, Some("admin")).await;
    assert_ne!(first.id, second.id);
    assert_eq!(second.audience, CardAudience::Admins);
    assert_eq!(
        b.s.bus
            .confirmations()
            .may_answer(&second.id, Some("admin")),
        Some(true)
    );
    assert_eq!(
        b.s.bus
            .confirmations()
            .may_answer(&second.id, Some("alice")),
        Some(false)
    );
    assert!(!b.installed(id));
    b.s.answer(&second.id, Answer::Approve).unwrap();
    assert!(!failed(&call.await.unwrap()));
    assert!(b.installed(id));
    assert_eq!(b.s.bus.confirmations().list(None).1.len(), 2);
}
