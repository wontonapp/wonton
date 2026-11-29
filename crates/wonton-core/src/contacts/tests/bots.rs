//! 同机 Bot 成立联系人：另一方主人批准才算数，互相请求直接成立，任一方删除两边都没了。

use super::*;

#[tokio::test]
async fn same_server_bots_become_contacts_once_the_other_keeper_approves() {
    let net = Arc::new(Net::default());
    let home = Server::start(&net, "a.test");
    let alice_bot = home.bot("alice", "alice");
    let bob_bot = home.bot("bob", "bob");

    let rows = home
        .contacts
        .request(&alice_bot, "alice", &bot_request("@hermes-bob:a.test"))
        .await
        .unwrap();
    assert_eq!(rows[0].state, ContactState::Pending);
    assert_eq!(rows[0].remote, None, "同机的联系人没有服务器那一段");
    assert_eq!(
        state(&home, &bob_bot, "@hermes-alice:a.test"),
        Some(ContactState::Incoming)
    );
    // 等 Bob 处理：进他的“等你确认”，推到他的设备；Alice 那里没有。
    let pending = home.contacts.pending_for("bob");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].bot, bob_bot);
    assert_eq!(
        pending[0].contact.keeper_display_name.as_deref(),
        Some("ALICE")
    );
    assert!(home.contacts.pending_for("alice").is_empty());
    let pushed = home.effects.pushed.lock().unwrap().clone();
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].0, "bob");
    assert_eq!(pushed[0].1.user_id, "@hermes-alice:a.test");
    assert!(home.rebuilt().is_empty(), "还没成立，不重建");

    // 不是 Bob 的 Bot，Alice 替他同意不了。
    let refused = home
        .contacts
        .approve(&bob_bot, "alice", "@hermes-alice:a.test")
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ContactError::NotKeeper);

    home.contacts
        .approve(&bob_bot, "bob", "@hermes-alice:a.test")
        .await
        .unwrap();
    assert_eq!(
        state(&home, &alice_bot, "@hermes-bob:a.test"),
        Some(ContactState::Active)
    );
    assert_eq!(
        state(&home, &bob_bot, "@hermes-alice:a.test"),
        Some(ContactState::Active)
    );
    assert!(home.contacts.pending_for("bob").is_empty());
    let mut rebuilt = home.rebuilt();
    rebuilt.sort();
    assert_eq!(rebuilt, ["alice", "bob"], "两个 Bot 的名单都变了");
    assert_eq!(
        home.contacts.allowed_users("@hermes-alice:a.test"),
        ["@hermes-bob:a.test"]
    );

    // 任何一方删掉，两边都没了，两边都重建。
    home.contacts
        .remove(&bob_bot, "bob", "@hermes-alice:a.test")
        .await
        .unwrap();
    assert_eq!(state(&home, &alice_bot, "@hermes-bob:a.test"), None);
    assert!(
        home.contacts
            .allowed_users("@hermes-alice:a.test")
            .is_empty()
    );
    assert_eq!(home.rebuilt().len(), 4);
}

#[tokio::test]
async fn requesting_a_bot_that_already_asked_approves_both_sides() {
    let net = Arc::new(Net::default());
    let home = Server::start(&net, "a.test");
    let alice_bot = home.bot("alice", "alice");
    let bob_bot = home.bot("bob", "bob");
    home.contacts
        .request(&bob_bot, "bob", &bot_request("@hermes-alice:a.test"))
        .await
        .unwrap();
    home.contacts
        .request(&alice_bot, "alice", &bot_request("@hermes-bob:a.test"))
        .await
        .unwrap();
    assert_eq!(
        state(&home, &alice_bot, "@hermes-bob:a.test"),
        Some(ContactState::Active)
    );
    assert_eq!(
        state(&home, &bob_bot, "@hermes-alice:a.test"),
        Some(ContactState::Active)
    );
}
