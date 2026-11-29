//! 请求先校验再落记录：坏用户名、没配对、Bot 不存在都拒绝；查无此人记下，重复请求算重复。

use super::*;

#[tokio::test]
async fn requests_are_checked_before_anything_is_recorded() {
    let net = Arc::new(Net::default());
    let home = Server::start(&net, "a.test");
    let alice_bot = home.bot("alice", "alice");
    let request = |user: &str| ask(&home, &alice_bot, bot_request(user));
    for user in [
        "hermes-bob",
        "@hermes-bob",
        "@:a.test",
        "@hermes-alice:a.test",
    ] {
        let refused = request(user).await.unwrap_err();
        assert_eq!(refused.kind, ContactError::InvalidUserId, "{user}");
    }
    let refused = request("@hermes-x:unpaired.test").await.unwrap_err();
    assert_eq!(refused.kind, ContactError::NotPaired);
    let missing = BotRef {
        plugin_id: "ai.nous.hermes".into(),
        bot: "gone".into(),
    };
    let refused = home
        .contacts
        .request(&missing, "alice", &bot_request("@hermes-bob:a.test"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ContactError::BotNotFound);
    assert!(home.contacts.view(&alice_bot).is_empty());

    // 本机没有这个 Bot：记成“没有这个人”。再请求一次就是重发，已发出的再请求是重复。
    request("@hermes-nobody:a.test").await.unwrap();
    assert_eq!(
        state(&home, &alice_bot, "@hermes-nobody:a.test"),
        Some(ContactState::NotFound)
    );
    home.bot("bob", "bob");
    request("@hermes-bob:a.test").await.unwrap();
    let refused = request("@hermes-bob:a.test").await.unwrap_err();
    assert_eq!(refused.kind, ContactError::AlreadyContact);
}
