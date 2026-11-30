//! 改 Bot 资料会把资料版本推大并唤醒长轮询。

use super::*;

#[tokio::test]
async fn profile_update_advances_profile_rev_and_wakes_long_polls() {
    let h = Home::start(Duration::from_secs(60)).await;
    let before = h.report(None).await;
    assert_eq!(before.bots[0].profile_rev, 0);

    let app = h.app.clone();
    let request = h.request(Some(before.rev), Some(h.peer));
    let pending = tokio::spawn(async move { report(app.oneshot(request).await.unwrap()).await });

    let updated = h
        .gateway
        .plugins
        .update_bot_profile(
            &id(),
            BotProfileUpdate {
                name: Some("新的名字".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.profile_rev, 1);

    let woken = tokio::time::timeout(Duration::from_secs(2), pending)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(woken.bots[0].profile_rev, 1);
    assert!(woken.rev > before.rev);

    let fresh = h.report(None).await;
    assert_eq!(fresh.bots[0].profile_rev, 1);
}
