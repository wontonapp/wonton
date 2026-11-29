use std::time::Duration;

use url::Url;
use wonton_l10n::l10n;
use wonton_protocol::{
    CONFIRMATIONS_PATH, CONFIRMATIONS_WAIT_SECS, ChatFailure, ChatProblem, ConfirmationCard,
    ConfirmationList, ProxySettings, confirmation_path,
};

use super::super::login::proxy_url;
use super::ANSWER_TIMEOUT;
use super::errors::{error_message, failure_reason};
use crate::l10n::{CATALOG, language};

/// 长轮询最多挂 [`CONFIRMATIONS_WAIT_SECS`]，客户端的超时要比它长。
const POLL_TIMEOUT: Duration = Duration::from_secs(CONFIRMATIONS_WAIT_SECS + 10);

/// 走本地代理的客户端，核心凭隧道身份认出这台已配对设备。
pub(super) fn tunnel_client(
    proxy: &ProxySettings,
    timeout: Duration,
) -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .proxy(reqwest::Proxy::all(proxy_url(proxy))?)
        .timeout(timeout)
        .build()
}

/// `GET <核心地址>/_wonton/api/confirmations?after=<revision>`：等回答的和结束的卡片。带 `after` 时核心没有更新的
/// 就挂住，所以超时比 [`CONFIRMATIONS_WAIT_SECS`] 长。
pub(crate) async fn fetch_list(
    core_url: Url,
    proxy: ProxySettings,
    after: Option<u64>,
) -> Result<ConfirmationList, ChatProblem> {
    let failed = |reason, message: String| ChatProblem {
        reason,
        message: l10n!(
            CATALOG,
            language(),
            "chat-confirmations-list-failed",
            message = message
        ),
    };
    let mut url = match core_url.join(CONFIRMATIONS_PATH) {
        Ok(url) => url,
        Err(error) => return Err(failed(ChatFailure::InvalidInput, error.to_string())),
    };
    if let Some(after) = after {
        url.query_pairs_mut()
            .append_pair("after", &after.to_string());
    }
    let client = match tunnel_client(&proxy, POLL_TIMEOUT) {
        Ok(client) => client,
        Err(error) => return Err(failed(ChatFailure::Upstream, error.to_string())),
    };
    let response = match client.get(url).send().await {
        Ok(response) => response,
        Err(error) => return Err(failed(ChatFailure::TransportUnavailable, error.to_string())),
    };
    let status = response.status().as_u16();
    let body = match response.bytes().await {
        Ok(body) => body,
        Err(error) => return Err(failed(ChatFailure::TransportUnavailable, error.to_string())),
    };
    if !(200..300).contains(&status) {
        return Err(failed(failure_reason(status), error_message(status, &body)));
    }
    serde_json::from_slice(&body).map_err(|error| {
        failed(
            ChatFailure::Upstream,
            l10n!(
                CATALOG,
                language(),
                "chat-confirmation-response-unreadable",
                error = error.to_string()
            ),
        )
    })
}

/// `GET <核心地址>/_wonton/api/confirmations/{id}`：一张卡片。`Ok(None)` 是核心说没有这张卡片：回答过了、
/// 结束太久被移出、或者核心重启过把它忘了。
pub(crate) async fn fetch_card(
    core_url: Url,
    proxy: ProxySettings,
    id: &str,
) -> Result<Option<ConfirmationCard>, ChatProblem> {
    let failed = |reason, message: String| ChatProblem {
        reason,
        message: l10n!(
            CATALOG,
            language(),
            "chat-confirmation-fetch-failed",
            message = message
        ),
    };
    let url = match core_url.join(&confirmation_path(id)) {
        Ok(url) => url,
        Err(error) => return Err(failed(ChatFailure::InvalidInput, error.to_string())),
    };
    let client = match tunnel_client(&proxy, ANSWER_TIMEOUT) {
        Ok(client) => client,
        Err(error) => return Err(failed(ChatFailure::Upstream, error.to_string())),
    };
    let response = match client.get(url).send().await {
        Ok(response) => response,
        Err(error) => return Err(failed(ChatFailure::TransportUnavailable, error.to_string())),
    };
    let status = response.status().as_u16();
    if status == 404 {
        return Ok(None);
    }
    let body = match response.bytes().await {
        Ok(body) => body,
        Err(error) => return Err(failed(ChatFailure::TransportUnavailable, error.to_string())),
    };
    if !(200..300).contains(&status) {
        return Err(failed(failure_reason(status), error_message(status, &body)));
    }
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|error| failed(ChatFailure::Upstream, error.to_string()))
}
