//! 位置点：重传去重、按测量时间回查、不认识的写法落 `Other`。

use super::*;

/// 收点：同一个设备的同一个测量时间重传只留一份，回查按测量时间从早到晚；不认识的 `_type` 落 `Other`。
pub(super) async fn points(
    client: &PersonalDataClient,
    http: &reqwest::Client,
    endpoint: &Endpoint,
    now: u64,
) {
    let now_s = now / 1000;
    let first = point(now_s - HOUR_MS / 1000, "phone");
    let second = point(now_s, "phone");
    for point in [&first, &second, &first] {
        assert_eq!(
            client.write_location(ALICE, point).await.unwrap().accepted,
            1
        );
    }
    let DataQueryResult::Location { points } = client
        .query(ALICE, "location", now - 2 * HOUR_MS, now + 2 * HOUR_MS)
        .await
        .unwrap()
    else {
        panic!("位置查询应当是位置形状");
    };
    assert_eq!(points.len(), 2);
    assert_eq!(points[0].tst, first.tst);
    assert_eq!(points[0].tid, "phone");
    assert_eq!(points[0].acc, 12.0);
    assert_eq!(points[1].tst, second.tst);

    // 比提供方新的位置写法：不认识 `_type` 落 `Other`，多余字段原样留着（导出里核对）。
    let (status, _) = raw(
        http,
        endpoint,
        Method::POST,
        LOCATION_PATH,
        Some(ALICE),
        Some(json!({
            "_type": "waypoint",
            "lat": 39.9,
            "lon": 116.4,
            "acc": 20.0,
            "tst": now_s + 600,
            "tid": "phone",
            "batt": 88,
        })),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK);
    // 测量时间是秒，查询是毫秒：从下一整秒起查，免得把上一秒的点也带上。
    let after = (now_s + 1) * 1000;
    let DataQueryResult::Location { points } = client
        .query(ALICE, "location", after, after + 2 * HOUR_MS)
        .await
        .unwrap()
    else {
        panic!("位置查询应当是位置形状");
    };
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].kind, LocationPointKind::Other);
}
