//! 撤回与保存期限：按类型按时间段删、到期删、`Never` 立即删、不认识的期限不提前删。

use super::*;

/// 撤回时按类型按时间段删；保存期限到期删，`Never` 的收下就删，不认识的期限不提前删。
pub(super) async fn delete_and_retention(client: &PersonalDataClient, now: u64) {
    let CleanupResult { deleted } = client
        .delete(ALICE, "steps", now - 61 * DAY_MS, now - 59 * DAY_MS)
        .await
        .unwrap();
    assert_eq!(deleted, 1);
    let (samples, _) = healthy(client.query(ALICE, "steps", now - 90 * DAY_MS, now).await);
    assert_eq!(samples.len(), 1);

    let CleanupResult { deleted } = client
        .cleanup(
            ALICE,
            vec![
                retained("location", RetentionPolicy::Never),
                retained("steps", RetentionPolicy::Days { days: 30 }),
                retained("sleep", RetentionPolicy::Days { days: 1 }),
                retained("heart_rate", RetentionPolicy::Days { days: 7 }),
            ],
        )
        .await
        .unwrap();
    assert_eq!(deleted, 4);
    assert_eq!(
        client
            .write_location(ALICE, &point(now / 1000 + 20, "phone"))
            .await
            .unwrap()
            .accepted,
        0
    );
    let DataQueryResult::Location { points } = client
        .query(ALICE, "location", now, now + 2 * HOUR_MS)
        .await
        .unwrap()
    else {
        panic!("位置查询应当是位置形状");
    };
    assert!(points.is_empty());
    let (samples, _) = healthy(client.query(ALICE, "sleep", now - 4 * DAY_MS, now).await);
    assert!(samples.is_empty());
    let (samples, _) = healthy(
        client
            .query(ALICE, "heart_rate", now - HOUR_MS, now + HOUR_MS)
            .await,
    );
    assert_eq!(samples.len(), 1);

    // 比核心新的期限：按最长的处理，不提前删。
    let CleanupResult { deleted } = client
        .cleanup(ALICE, vec![retained("steps", RetentionPolicy::Other)])
        .await
        .unwrap();
    assert_eq!(deleted, 0);
    let (samples, _) = healthy(client.query(ALICE, "steps", now - 90 * DAY_MS, now).await);
    assert_eq!(samples.len(), 1);
}
