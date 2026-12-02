//! 原始写法：不认识的按键原样直接进，删除也能走原始请求。

use super::*;

/// 原始写法也能直接进，删除也走原始请求。
pub(super) async fn raw_writes(
    client: &PersonalDataClient,
    http: &reqwest::Client,
    endpoint: &Endpoint,
    now: u64,
) {
    let (status, accepted) = raw(
        http,
        endpoint,
        Method::POST,
        LOCATION_PATH,
        Some(BOB),
        Some(json!({
            "_type": "location",
            "lat": 1.0,
            "lon": 2.0,
            "acc": 3.0,
            "tst": now / 1000,
            "tid": "tablet",
        })),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK);
    assert_eq!(accepted["accepted"], 1);
    assert_eq!(client.export(BOB).await.unwrap().location.len(), 1);
    let (_, deleted) = raw(
        http,
        endpoint,
        Method::DELETE,
        &wonton_protocol::data_path("location", 0, u64::MAX),
        Some(BOB),
        None,
    )
    .await;
    assert_eq!(deleted["deleted"], 1);
    assert_eq!(DATA_PATH, "/data");
    assert_eq!(CLEANUP_PATH, "/cleanup");
}
