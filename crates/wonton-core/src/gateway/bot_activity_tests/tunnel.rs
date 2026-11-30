//! 真实隧道上取活动快照，再用长轮询读到新的计数。

use super::*;

#[tokio::test]
async fn activity_snapshots_reach_the_owner_over_a_real_tunnel() {
    let h = Home::start(Duration::from_secs(60)).await;
    let device = SecretKey::generate();
    h.tunnel().devices.add(device.public(), None).unwrap();
    let phone = Phone::connect(device, h.tunnel()).await;
    let (status, _, body) = phone.get(CORE, BOT_ACTIVITY_PATH).await;
    assert_eq!(status, StatusCode::OK);
    let snapshot: BotActivityReport = serde_json::from_str(&body).unwrap();
    assert!(snapshot.bots[0].running);
    assert_eq!(snapshot.bots[0].user_id, "@activity:test");
    let active = h.gateway.plugins.activity.start_tool(&id());
    let path = format!("{BOT_ACTIVITY_PATH}?after={}", snapshot.rev);
    let (status, _, body) = phone.get(CORE, &path).await;
    assert_eq!(status, StatusCode::OK);
    let active_report: BotActivityReport = serde_json::from_str(&body).unwrap();
    assert_eq!(active_report.bots[0].tool_calls, 1);
    drop(active);
}
