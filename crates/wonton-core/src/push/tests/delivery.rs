//! 推送发到哪些设备：未知 pushkey 和已吊销设备回 rejected，410 的订阅忘掉，只有计数的不发。

use super::common::*;

#[tokio::test]
async fn unknown_pushkeys_and_revoked_devices_are_rejected_without_pushing() {
    let home = Home::start().await;

    let unknown = notification("not-a-registered-pushkey");
    assert_eq!(
        home.push.notify(&unknown).await.unwrap(),
        ["not-a-registered-pushkey"]
    );

    home.devices.remove(&home.device).unwrap();
    assert_eq!(
        home.push
            .notify(&notification(&home.pushkey))
            .await
            .unwrap(),
        std::slice::from_ref(&home.pushkey),
        "已吊销的设备：回 rejected，Tuwunel 随之删掉 pusher"
    );
    assert!(home.push.registration(&home.device).is_none(), "登记也删了");
    assert!(home.service.take().is_empty(), "没有发出任何推送");
}

#[tokio::test]
async fn a_gone_subscription_is_rejected_and_forgotten() {
    let home = Home::start().await;
    home.service.answer(StatusCode::GONE);

    let rejected = home
        .push
        .notify(&notification(&home.pushkey))
        .await
        .unwrap();

    assert_eq!(rejected, std::slice::from_ref(&home.pushkey));
    assert!(home.push.registration(&home.device).is_none());
}

#[tokio::test]
async fn counts_only_notifications_are_not_forwarded() {
    let home = Home::start().await;
    let request: NotifyRequest = serde_json::from_value(json!({
        "notification": {
            "counts": {"unread": 0},
            "devices": [{"app_id": "app.wonton.android", "pushkey": home.pushkey}],
        }
    }))
    .unwrap();

    assert!(
        home.push
            .notify(&request.notification)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(home.service.take().is_empty());
}
