//! `personal_data` 能力的契约测试（ADR-0098 第 5 节）：同一组用例跑在两个互不相干的假提供方上。
//!
//! 用例只用契约里写的东西——路径、`X-Wonton-User`、按使用方的凭据、JSON 形状——断言两边的结果一样，
//! 换提供方时核心不用改。非 2xx 一律回 [`PersonalDataProblem`]，不认识的取值落 `Other`。
//! 某个提供方按用途换了上游也能过这组用例（假提供方一个按索引存，一个从头扫）。

use std::time::Duration;

use hyper::Method;
use serde_json::{Value, json};
use wonton_protocol::{
    CLEANUP_PATH, CleanupResult, DATA_PATH, DataQueryResult, EXPORT_PATH, HEALTH_PATH,
    HealthSample, HealthSamples, HealthValue, LOCATION_PATH, LocationPoint, LocationPointKind,
    PersonalDataFailure, PersonalDataProblem, QUERY_PATH, RetentionPolicy, RetentionSetting,
    SleepStage, WONTON_USER_HEADER,
};

use super::super::personal_data::PersonalDataClient;
use super::super::upstreams::Endpoint;
use crate::http::HttpClient;

mod common;
mod exports;
mod failures;
mod health;
mod map;
mod points;
mod raw_writes;
mod retention;
mod scan;
mod serve;

use common::*;
use exports::exports_are_per_person;
use failures::failures;
use health::health;
use points::points;
use raw_writes::raw_writes;
use retention::delete_and_retention;

async fn contract(endpoint: Endpoint) {
    let client =
        PersonalDataClient::new(endpoint.clone(), serve::KEY.into(), HttpClient::new()).unwrap();
    let http = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap();
    let now = serve::now_ms();
    points(&client, &http, &endpoint, now).await;
    health(&client, &http, &endpoint, now).await;
    exports_are_per_person(&client, &http, &endpoint, now).await;
    delete_and_retention(&client, now).await;
    failures(&client, &http, &endpoint, now).await;
    raw_writes(&client, &http, &endpoint, now).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_indexed_provider_satisfies_the_contract() {
    let (endpoint, _served) = serve::start(map::MapStore::new()).await;
    contract(endpoint).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scanning_provider_satisfies_the_contract() {
    let (endpoint, _served) = serve::start(scan::ScanStore::new()).await;
    contract(endpoint).await;
}

/// 提供方在宿主网络时不能连 TCP，客户端要经它的 unix 套接字送请求，数据主体和凭据照带。
#[tokio::test]
async fn a_host_network_provider_is_reached_over_its_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("store.sock");
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let serving = tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let service = hyper::service::service_fn(
                    |request: hyper::Request<hyper::body::Incoming>| async move {
                        assert_eq!(request.uri().path(), QUERY_PATH);
                        assert_eq!(request.headers()[WONTON_USER_HEADER], ALICE);
                        assert_eq!(
                            request.headers()["authorization"],
                            format!("Bearer {}", serve::KEY)
                        );
                        Ok::<_, std::convert::Infallible>(hyper::Response::new(
                            axum::body::Body::from(
                                r#"{"kind":"health","samples":[],"synced_through_ms":7}"#,
                            ),
                        ))
                    },
                );
                hyper::server::conn::http1::Builder::new()
                    .serve_connection(hyper_util::rt::TokioIo::new(stream), service)
                    .await
                    .unwrap();
            });
        }
    });
    let client = PersonalDataClient::new(
        Endpoint::unix(&socket),
        serve::KEY.into(),
        HttpClient::new(),
    )
    .unwrap();
    let (samples, synced) = healthy(client.query(ALICE, "steps", 0, 10).await);
    assert!(samples.is_empty());
    assert_eq!(synced, Some(7));
    serving.abort();
}
