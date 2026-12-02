//! 各用例共用的数据主体、时间常量、样例和原始请求。

use super::*;

pub(super) const ALICE: &str = "@alice:example.org";
pub(super) const BOB: &str = "@bob:example.org";
pub(super) const DAY_MS: u64 = 86_400_000;
pub(super) const HOUR_MS: u64 = 3_600_000;

pub(super) fn point(tst: u64, tid: &str) -> LocationPoint {
    LocationPoint {
        kind: LocationPointKind::Location,
        lat: 39.904_2,
        lon: 116.407_4,
        acc: 12.0,
        tst,
        tid: tid.into(),
    }
}

pub(super) fn steps(start_ms: u64, source_id: &str) -> HealthSample {
    HealthSample {
        type_name: "steps".into(),
        start_ms,
        end_ms: None,
        value: HealthValue::Quantity {
            value: 1_200.0,
            unit: "count".into(),
        },
        source_id: source_id.into(),
    }
}

pub(super) fn sample(type_name: &str, start_ms: u64, source_id: &str) -> HealthSample {
    HealthSample {
        type_name: type_name.into(),
        start_ms,
        end_ms: None,
        value: HealthValue::Quantity {
            value: 70.0,
            unit: "count/min".into(),
        },
        source_id: source_id.into(),
    }
}

pub(super) fn batch(samples: Vec<HealthSample>, synced_through_ms: Option<u64>) -> HealthSamples {
    HealthSamples {
        samples,
        synced_through_ms,
    }
}

pub(super) fn retained(type_name: &str, policy: RetentionPolicy) -> RetentionSetting {
    RetentionSetting {
        type_name: type_name.into(),
        retention: policy,
    }
}

pub(super) fn healthy(
    result: Result<DataQueryResult, PersonalDataProblem>,
) -> (Vec<HealthSample>, Option<u64>) {
    match result {
        Ok(DataQueryResult::Health {
            samples,
            synced_through_ms,
        }) => (samples, synced_through_ms),
        other => panic!("应当是健康形状：{other:?}"),
    }
}

/// 原始请求：用来扮演比提供方新的核心，写它还不认识的取值，或者故意不带数据主体。
pub(super) async fn raw(
    http: &reqwest::Client,
    endpoint: &Endpoint,
    method: Method,
    path: &str,
    user: Option<&str>,
    body: Option<Value>,
) -> (reqwest::StatusCode, Value) {
    let mut request = http
        .request(method, endpoint.url(path))
        .header("authorization", format!("Bearer {}", serve::KEY));
    if let Some(user) = user {
        request = request.header(WONTON_USER_HEADER, user);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status();
    let bytes = response.bytes().await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
