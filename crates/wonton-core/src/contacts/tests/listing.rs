//! 列表排序与重启：等你确认的排前面，请求不过期，重启后还在、照批不误。

use super::*;

#[tokio::test]
async fn incoming_requests_are_listed_first_and_survive_a_restart() {
    let net = Arc::new(Net::default());
    let home = Server::start(&net, "a.test");
    let alice_bot = home.bot("alice", "alice");
    home.bot("bob", "bob");
    home.bot("carol", "carol");
    home.contacts
        .request(&alice_bot, "alice", &bot_request("@hermes-bob:a.test"))
        .await
        .unwrap();
    let carol_bot = BotRef {
        plugin_id: "ai.nous.hermes".into(),
        bot: "carol".into(),
    };
    home.contacts
        .request(&carol_bot, "carol", &bot_request("@hermes-alice:a.test"))
        .await
        .unwrap();
    let order: Vec<_> = home
        .contacts
        .view(&alice_bot)
        .into_iter()
        .map(|c| c.state)
        .collect();
    assert_eq!(order, [ContactState::Incoming, ContactState::Pending]);

    let home = home.restart(&net, "a.test");
    let pending = home.contacts.pending_for("alice");
    assert_eq!(pending.len(), 1, "请求不过期，重启后还在");
    assert_eq!(pending[0].contact.user_id, "@hermes-carol:a.test");
    home.contacts
        .approve(&alice_bot, "alice", "@hermes-carol:a.test")
        .await
        .unwrap();
    assert_eq!(
        state(&home, &carol_bot, "@hermes-alice:a.test"),
        Some(ContactState::Active)
    );
}
