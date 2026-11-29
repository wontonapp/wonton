//! 对方家里的人：接受邀请后才成立；删掉等待中的邀请要撤回，撤不回时留着这一行。

use super::*;

#[tokio::test]
async fn a_person_becomes_a_contact_only_after_accepting_the_invite() {
    let net = Arc::new(Net::default());
    let home = Server::start(&net, "a.test");
    let _peer = Server::start(&net, "b.test");
    let alice_bot = home.bot("alice", "alice");
    let rows = home
        .contacts
        .request(&alice_bot, "alice", &person_request("@xiaohong:b.test"))
        .await
        .unwrap();
    assert_eq!(rows[0].kind, ContactKind::Person);
    assert_eq!(rows[0].state, ContactState::Pending, "接受前是“等对方接受”");
    assert_eq!(rows[0].remote.as_ref().unwrap().server_name, "b.test");
    assert_eq!(
        rows[0].remote.as_ref().unwrap().peer_status,
        Some(PeerStatus::Connected)
    );
    assert_eq!(*home.invites.sent.lock().unwrap(), ["@xiaohong:b.test"]);
    assert!(net.queued().is_empty(), "人不经核心之间的请求");
    assert!(home.effects.pushed.lock().unwrap().is_empty());

    // 没处理（包括忽略）时一直等着。
    home.contacts.check_people().await;
    assert_eq!(
        state(&home, &alice_bot, "@xiaohong:b.test"),
        Some(ContactState::Pending)
    );
    assert!(
        home.contacts
            .allowed_users("@hermes-alice:a.test")
            .is_empty()
    );

    home.invites
        .states
        .lock()
        .unwrap()
        .insert("!dm-@xiaohong:b.test".into(), InviteeState::Joined);
    let rows = home.contacts.list(&alice_bot, "alice").await.unwrap();
    assert_eq!(rows[0].state, ContactState::Active);
    assert_eq!(home.rebuilt(), ["alice"]);
    assert_eq!(
        home.contacts.allowed_users("@hermes-alice:a.test"),
        ["@xiaohong:b.test"]
    );
}

#[tokio::test]
async fn removing_a_waiting_person_withdraws_the_invite_or_keeps_the_row() {
    let net = Arc::new(Net::default());
    let home = Server::start(&net, "a.test");
    let _peer = Server::start(&net, "b.test");
    let alice_bot = home.bot("alice", "alice");
    home.contacts
        .request(&alice_bot, "alice", &person_request("@xiaohong:b.test"))
        .await
        .unwrap();
    *home.invites.withdraw_fails.lock().unwrap() = true;
    let failed = home
        .contacts
        .remove(&alice_bot, "alice", "@xiaohong:b.test")
        .await
        .unwrap_err();
    assert_eq!(failed.kind, ContactError::Upstream);
    assert_eq!(
        state(&home, &alice_bot, "@xiaohong:b.test"),
        Some(ContactState::Pending)
    );

    *home.invites.withdraw_fails.lock().unwrap() = false;
    home.contacts
        .remove(&alice_bot, "alice", "@xiaohong:b.test")
        .await
        .unwrap();
    assert_eq!(state(&home, &alice_bot, "@xiaohong:b.test"), None);
    assert_eq!(
        *home.invites.withdrawn.lock().unwrap(),
        ["!dm-@xiaohong:b.test"]
    );
}
