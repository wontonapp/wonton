//! 家人的视角：旧房间还认得出私人 Bot，但主人的活动计数不借给家人。

use super::*;

/// 家人的列表和活动都不借用主人的私人 Bot：身份仍能对上旧房间，但计数不算他的。
#[tokio::test]
async fn a_family_device_sees_the_private_bot_without_its_activity() {
    let h = Home::start(Duration::from_secs(60)).await;
    let _active = h.gateway.plugins.activity.start_model(&id());
    let owner = h.report(None).await;
    assert_eq!(
        owner.bots[0].chat,
        wonton_protocol::BotChatAvailability::Available
    );
    assert_eq!(owner.bots[0].model_requests, 1);

    let mia = h.family_peer();
    let family = report(
        h.app
            .clone()
            .oneshot(h.request(None, Some(mia)))
            .await
            .unwrap(),
    )
    .await;
    let bot = family
        .bots
        .iter()
        .find(|bot| bot.user_id == "@activity:test")
        .expect("旧房间还认得出这个 Bot");
    assert_eq!(bot.model_requests, 0);
    assert_eq!((bot.tool_calls, bot.waiting, bot.running), (0, 0, false));
    assert_eq!(
        bot.chat,
        wonton_protocol::BotChatAvailability::Unavailable {
            reason: wonton_protocol::BotChatUnavailable::AppNotShared,
        }
    );
}
