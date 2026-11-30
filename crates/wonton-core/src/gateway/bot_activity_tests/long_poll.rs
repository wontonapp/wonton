//! 活动版本的长轮询：当前版本就挂住，计数一变当场唤醒；没变就挂到时限返回。

use super::*;

#[tokio::test]
async fn a_current_revision_waits_and_a_counter_change_releases_it() {
    let h = Home::start(Duration::from_secs(60)).await;
    let initial = h.report(None).await;
    let waiting = h.report(Some(initial.rev));
    tokio::pin!(waiting);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), waiting.as_mut())
            .await
            .is_err()
    );
    let active = h.gateway.plugins.activity.start_model(&id());
    let changed = tokio::time::timeout(Duration::from_secs(2), waiting)
        .await
        .unwrap();
    assert!(changed.rev > initial.rev);
    assert_eq!(changed.bots[0].model_requests, 1);
    drop(active);
    for after in [initial.rev, u64::MAX] {
        let current = tokio::time::timeout(Duration::from_secs(2), h.report(Some(after)))
            .await
            .unwrap();
        assert_eq!(current.bots[0].model_requests, 0);
        assert!(current.rev > changed.rev);
    }
}

#[tokio::test]
async fn unchanged_activity_returns_when_the_long_poll_limit_expires() {
    let h = Home::start(Duration::from_secs(60)).await;
    let initial = h.report(None).await;
    let start = tokio::time::Instant::now();
    let current = tokio::time::timeout(
        Duration::from_secs(BOT_ACTIVITY_WAIT_SECS + 3),
        h.report(Some(initial.rev)),
    )
    .await
    .unwrap();
    assert!(start.elapsed() >= Duration::from_secs(BOT_ACTIVITY_WAIT_SECS));
    assert_eq!(current, initial);
}
