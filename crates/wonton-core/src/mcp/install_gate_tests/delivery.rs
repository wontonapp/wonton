//! 投递失败不摘共享卡：一个管理员送不到仍留给别人答；一个都送不到报 Unavailable。

use super::*;

#[tokio::test]
async fn one_unreachable_admin_does_not_remove_the_shared_card() {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    member(&s, "admin", "admin", MemberStatus::Joined);
    member(&s, "alice", "friend", MemberStatus::Joined);
    let notifier = Arc::new(AdminDevices::default());
    let confirmations = Arc::new(Confirmations::new(
        notifier.clone(),
        Duration::from_secs(60),
    ));
    let bus = Bus::new(
        s.manager.clone(),
        confirmations,
        Arc::new(super::super::audit::Audit::new(
            s.dir.path().join("admin-audit.jsonl"),
        )),
    );
    bus.attach_people(
        "test".into(),
        s.members.clone(),
        s.bus.people.get().unwrap().roles.clone(),
    );
    let ask = tokio::spawn({
        let bus = bus.clone();
        async move {
            bus.ask_plugin_admin("alice/device:abc".into(), draft())
                .await
        }
    });
    let pending = card(&bus, Some("admin")).await;
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let delivered = notifier.delivered.notified();
            if notifier.recipients.lock().unwrap().len() == 2 {
                break;
            }
            delivered.await;
        }
    })
    .await
    .expect("administrator notifications were not delivered");
    assert_eq!(
        *notifier.recipients.lock().unwrap(),
        [None, Some("admin".into())]
    );
    assert_eq!(bus.confirmations().list(None).0[0].id, pending.id);
    assert_eq!(pending.audience, CardAudience::Admins);
    let behalf = pending.on_behalf.as_ref().expect("管理员卡片要写替谁");
    assert_eq!(behalf.display_name, "alice");
    assert_eq!(behalf.user_id, "@alice:test");
    assert_eq!(
        bus.confirmations().may_answer(&pending.id, Some("alice")),
        Some(false)
    );
    bus.answer_card(&pending.id, Answer::Approve, None, "admin")
        .unwrap();
    let ticket = ask.await.unwrap().unwrap();
    assert_eq!(ticket.id(), pending.id);
    bus.confirmations()
        .finish(
            ticket,
            ConfirmationState::Succeeded {
                message: "done".into(),
            },
        )
        .await;
    assert_eq!(
        bus.confirmations().list(Some("admin")).1[0]
            .answered_by
            .as_deref(),
        Some("admin")
    );

    let bus = Bus::new(
        s.manager.clone(),
        Arc::new(Confirmations::new(notifier, Duration::from_secs(60))),
        Arc::new(super::super::audit::Audit::new(
            s.dir.path().join("unavailable-audit.jsonl"),
        )),
    );
    assert!(matches!(
        bus.ask_plugin_admin("alice".into(), draft()).await,
        Err(Refusal::Unavailable(_))
    ));
}
