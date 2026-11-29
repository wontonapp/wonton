//! 拒绝与查无此人：Bot 请求被拒后对发起方显示已拒绝、可重发；邀请被拒或查无此人照记，
//! 连不上的人不记。

use super::*;

#[tokio::test]
async fn a_rejected_request_reads_declined_until_the_requester_clears_it() {
    let net = Arc::new(Net::default());
    let home = Server::start(&net, "a.test");
    let alice_bot = home.bot("alice", "alice");
    let shared = home.bot("helper", "owner");
    home.contacts
        .request(&alice_bot, "alice", &bot_request("@hermes-helper:a.test"))
        .await
        .unwrap();
    // 共享 Bot 由主人批。
    assert_eq!(home.contacts.pending_for("owner").len(), 1);
    let rows = home
        .contacts
        .reject(&shared, "owner", "@hermes-alice:a.test")
        .await
        .unwrap();
    assert!(rows.is_empty(), "拒绝后这一行消失");
    assert_eq!(
        state(&home, &alice_bot, "@hermes-helper:a.test"),
        Some(ContactState::Declined)
    );
    // 再拒一次：那一行已经不在了。
    let again = home
        .contacts
        .reject(&shared, "owner", "@hermes-alice:a.test")
        .await
        .unwrap_err();
    assert_eq!(again.kind, ContactError::ContactNotFound);
    // 发起方能清掉，也能重新请求。
    home.contacts
        .request(&alice_bot, "alice", &bot_request("@hermes-helper:a.test"))
        .await
        .unwrap();
    assert_eq!(
        state(&home, &alice_bot, "@hermes-helper:a.test"),
        Some(ContactState::Pending)
    );
    assert!(home.rebuilt().is_empty());
}

#[tokio::test]
async fn a_declined_or_unknown_person_is_recorded_and_an_unreachable_one_is_not() {
    let net = Arc::new(Net::default());
    let home = Server::start(&net, "a.test");
    let _peer = Server::start(&net, "b.test");
    let alice_bot = home.bot("alice", "alice");
    let ask = |user: &str| ask(&home, &alice_bot, person_request(user));

    *home.invites.next.lock().unwrap() = Some(Ok(InviteOutcome::Declined));
    ask("@blocked:b.test").await.unwrap();
    assert_eq!(
        state(&home, &alice_bot, "@blocked:b.test"),
        Some(ContactState::Declined)
    );

    *home.invites.next.lock().unwrap() = Some(Ok(InviteOutcome::NotFound));
    ask("@nobody:b.test").await.unwrap();
    assert_eq!(
        state(&home, &alice_bot, "@nobody:b.test"),
        Some(ContactState::NotFound)
    );

    *home.invites.next.lock().unwrap() = Some(Err(ContactFailure::new(
        ContactError::PeerUnreachable,
        "对方服务器 502",
    )));
    let failed = ask("@away:b.test").await.unwrap_err();
    assert_eq!(failed.kind, ContactError::PeerUnreachable);
    assert_eq!(
        state(&home, &alice_bot, "@away:b.test"),
        None,
        "什么都没记下"
    );

    // 探活说连不上时根本不发邀请。
    net.set_reach("b.test", PeerReach::Paired(PeerStatus::Offline));
    let sent_before = home.invites.sent.lock().unwrap().len();
    let failed = ask("@later:b.test").await.unwrap_err();
    assert_eq!(failed.kind, ContactError::PeerUnreachable);
    assert_eq!(home.invites.sent.lock().unwrap().len(), sent_before);

    // 他拒绝了邀请：“对方拒绝了”。
    net.set_reach("b.test", PeerReach::Paired(PeerStatus::Connected));
    ask("@xiaohong:b.test").await.unwrap();
    home.invites
        .states
        .lock()
        .unwrap()
        .insert("!dm-@xiaohong:b.test".into(), InviteeState::Left);
    home.contacts.check_people().await;
    assert_eq!(
        state(&home, &alice_bot, "@xiaohong:b.test"),
        Some(ContactState::Declined)
    );
    assert!(home.rebuilt().is_empty());
}
