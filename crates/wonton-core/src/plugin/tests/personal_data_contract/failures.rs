//! 失败：不存的类型、比核心新的形状和原因、凭据和请求头、写法不对的请求。

use super::*;

/// 不存的类型、比核心新的形状和原因、凭据和请求头、写法不对的请求。
pub(super) async fn failures(
    client: &PersonalDataClient,
    http: &reqwest::Client,
    endpoint: &Endpoint,
    now: u64,
) {
    let unsupported = client
        .query(ALICE, "vehicle_position", now, now)
        .await
        .unwrap_err();
    assert_eq!(unsupported.reason, PersonalDataFailure::NotSupported);
    assert!(unsupported.message.contains("vehicle_position"));
    match client.query(ALICE, "future_type", now, now).await {
        Ok(DataQueryResult::Other) => {}
        other => panic!("应当是不认识的形状：{other:?}"),
    }
    let novel = client
        .query(ALICE, "novel_failure", now, now)
        .await
        .unwrap_err();
    assert_eq!(novel.reason, PersonalDataFailure::Other);
    assert_eq!(novel.message, "手机和服务器的时间差太多");

    let wrong_key =
        PersonalDataClient::new(endpoint.clone(), "wrong".into(), HttpClient::new()).unwrap();
    let denied = wrong_key.query(ALICE, "steps", now, now).await.unwrap_err();
    assert_eq!(denied.reason, PersonalDataFailure::ProviderUnavailable);
    assert!(denied.message.contains("凭据"));
    let (status, missing) = raw(http, endpoint, Method::GET, QUERY_PATH, None, None).await;
    assert_eq!(status, reqwest::StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(missing["reason"], "provider_unavailable");
    assert!(
        missing["message"]
            .as_str()
            .unwrap()
            .contains(WONTON_USER_HEADER)
    );

    let (_, malformed) = raw(
        http,
        endpoint,
        Method::POST,
        LOCATION_PATH,
        Some(ALICE),
        Some(json!({"lat": 1.0})),
    )
    .await;
    assert_eq!(malformed["reason"], "provider_unavailable");
}
