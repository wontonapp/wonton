use url::Url;
use wonton_l10n::l10n;
use wonton_protocol::{ChatFailure, ChatProblem, CoreError, ProxySettings, window_path};

use super::super::ChatLink;
use super::errors::{error_message, failure_reason};
use super::requests::tunnel_client;
use super::{ANSWER_TIMEOUT, StopProgress};
use crate::l10n::{CATALOG, language};

/// `DELETE <核心地址>/_wonton/confirmations/{id}/window`。
pub(super) async fn send_stop(core_url: &Url, proxy: &ProxySettings, id: &str) -> StopProgress {
    let failed = |reason, message: String| {
        StopProgress::Failed(ChatProblem {
            reason,
            message: l10n!(
                CATALOG,
                language(),
                "chat-confirmation-stop-failed",
                message = message
            ),
        })
    };
    let url = match core_url.join(&window_path(id)) {
        Ok(url) => url,
        Err(error) => return failed(ChatFailure::InvalidInput, error.to_string()),
    };
    let client = match tunnel_client(proxy, ANSWER_TIMEOUT) {
        Ok(client) => client,
        Err(error) => return failed(ChatFailure::Upstream, error.to_string()),
    };
    // 请求可能已经到了核心，只是回应没回来。再点一次是安全的：已经停了的会回 404。
    let response = match client.delete(url).send().await {
        Ok(response) => response,
        Err(error) => {
            return failed(
                ChatFailure::TransportUnavailable,
                l10n!(
                    CATALOG,
                    language(),
                    "chat-confirmation-stop-lost",
                    error = error.to_string()
                ),
            );
        }
    };
    let status = response.status().as_u16();
    if (200..300).contains(&status) {
        return StopProgress::Stopped;
    }
    if status == 404 {
        return StopProgress::AlreadyEnded;
    }
    let body = response.bytes().await.unwrap_or_default();
    failed(failure_reason(status), error_message(status, &body))
}

impl ChatLink {
    /// 主人点了卡片上放行时段的“停止”：经隧道发给核心，进展放进 `answers`。
    pub(super) fn stop_confirmation_window(&self, id: String) -> Result<(), CoreError> {
        let not_connected = || CoreError::NotReady {
            reason: l10n!(CATALOG, language(), "chat-action-not-connected"),
        };
        let proxy = self.home.view().proxy.ok_or_else(not_connected)?;
        let core_url = self.home.core_url().ok_or_else(not_connected)?;
        if !self
            .answers
            .send_if_modified(|answers| answers.start_stop(&id))
        {
            return Ok(());
        }
        let answers = self.answers.clone();
        self.runtime.spawn(async move {
            let outcome = send_stop(&core_url, &proxy, &id).await;
            answers.send_modify(|answers| answers.finish_stop(id, outcome));
        });
        Ok(())
    }
}
