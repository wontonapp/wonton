//! 按人分开：鲍勃看不到爱丽丝的数据，导出也只有自己的。

use super::*;

/// 按人分开：鲍勃看不到爱丽丝的数据，导出也只有自己的。
pub(super) async fn exports_are_per_person(
    client: &PersonalDataClient,
    http: &reqwest::Client,
    endpoint: &Endpoint,
    now: u64,
) {
    let (samples, _) = healthy(client.query(BOB, "steps", now - 90 * DAY_MS, now).await);
    assert!(samples.is_empty());
    let exported = client.export(ALICE).await.unwrap();
    assert_eq!(exported.location.len(), 3);
    assert_eq!(exported.health.len(), 5);
    assert!(exported.exported_at_ms >= now - 1000);
    let wire = raw(http, endpoint, Method::GET, EXPORT_PATH, Some(ALICE), None)
        .await
        .1;
    assert_eq!(wire["location"][2]["_type"], "waypoint");
    assert_eq!(wire["location"][2]["batt"], 88);
    let bob = client.export(BOB).await.unwrap();
    assert!(bob.location.is_empty());
    assert!(bob.health.is_empty());
}
