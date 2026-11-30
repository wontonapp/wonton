//! 经本地代理发一次请求：固定的接口路径、超时，以及把核心和传输的错误翻成给主人看的话。

use std::time::Duration;

use reqwest::Method;
use url::Url;
use wonton_l10n::l10n;
use wonton_protocol::{ProxySettings, RelaySettingsSnapshot, RelaySettingsUpdate};

use super::l10n_text_with;
use crate::chat::proxy_url;
use crate::l10n::{CATALOG, language};

/// 固定的管理接口路径，拼在连接信息给的核心地址上。
pub(crate) const PATH: &str = "/_wonton/api/relays";
/// 整个请求（连上、发出、读完回应）最多等这么久：设置页的读写不该一直转圈。
const TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) struct Target {
    pub(crate) url: Url,
    pub(crate) proxy: ProxySettings,
}

/// 发一次请求，读回核心给的那一份表。非 2xx 带上服务器自己的说明。
pub(crate) async fn call(
    method: Method,
    target: Target,
    body: Option<&RelaySettingsUpdate>,
) -> Result<RelaySettingsSnapshot, String> {
    let client = reqwest::Client::builder()
        // 不复用连接：本地代理到回环地址，建连几乎没有代价；空闲的连接可能刚好被对面关掉。
        .pool_max_idle_per_host(0)
        .proxy(
            reqwest::Proxy::all(proxy_url(&target.proxy)).map_err(|error| {
                l10n_text_with("relays-invalid-proxy", "reason", error.to_string())
            })?,
        )
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| l10n_text_with("relays-http-client", "reason", error.to_string()))?;
    let mut request = client.request(method, target.url);
    if let Some(body) = body {
        request = request.json(body);
    }
    let response = request.send().await.map_err(|error| transport(&error))?;
    let status = response.status().as_u16();
    let bytes = response.bytes().await.map_err(|error| transport(&error))?;
    if !(200..300).contains(&status) {
        return Err(server_error(status, &bytes));
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| l10n_text_with("relays-invalid-response", "reason", error.to_string()))
}

fn transport(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        l10n!(
            CATALOG,
            language(),
            "relays-timeout",
            seconds = TIMEOUT.as_secs()
        )
    } else {
        l10n!(
            CATALOG,
            language(),
            "relays-request-failed",
            reason = error.to_string()
        )
    }
}

/// 核心的错误响应：`{"error": {"kind": …, "message": …}}`。
#[derive(serde::Deserialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(serde::Deserialize)]
struct ErrorDetail {
    kind: String,
    message: String,
}

fn server_error(status: u16, body: &[u8]) -> String {
    match serde_json::from_slice::<ErrorBody>(body) {
        Ok(body) => l10n!(
            CATALOG,
            language(),
            "relays-server-error",
            message = body.error.message,
            kind = body.error.kind
        ),
        Err(_) => l10n!(
            CATALOG,
            language(),
            "relays-server-status",
            status = u64::from(status)
        ),
    }
}
