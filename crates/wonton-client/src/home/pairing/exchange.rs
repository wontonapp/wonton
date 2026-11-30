use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use wonton_l10n::Lang;
use wonton_protocol::{JoinOutcome, PairingFailure, PairingStage, PairingStatus};
use wonton_tunnel::TunnelError;
use wonton_tunnel::pair::{self, PairResponse, PairingCode};

use super::super::HomeLink;
use super::super::bind::BindError;
use super::code::ticket;
use super::state::{PAIR_BIND_ATTEMPTS, PAIR_BIND_TIMEOUT};
use super::text::{PairingText, joining, rejected};

impl HomeLink {
    #[allow(clippy::too_many_lines)] // 绑定、交换和结果按顺序写完，拆开要用参数来回传 endpoint、时限和文案。
    pub(super) async fn pair_with(
        self: Arc<Self>,
        code: PairingCode,
        device_name: String,
        lang: Lang,
        attempt: u64,
        limit: Duration,
    ) {
        let started = Instant::now();
        let mut endpoint = None;
        tracing::info!(server = %code.server_id.fmt_short(), "pairing: connecting");
        // 绑定单独计时、单独重试：卡死的绑定一直不回来（见 `bind.rs`），换一次新的就好；它也不该吃掉交换的预算。
        let bound = self
            .bind_for_pairing(&code, lang, PAIR_BIND_TIMEOUT.min(limit))
            .await;
        let bound = match bound {
            Ok(bound) => {
                tracing::info!(elapsed = ?started.elapsed(), "pairing: bound the endpoint");
                Ok(bound)
            }
            Err(error) => Err(error),
        };
        let (outcome, bind_failed) = match bound {
            // 交换按小段计时：每段慢不占别的段；请求可能已经到了服务端时，客户端自己再确认一次。
            Ok(bound) => {
                let home = self.clone();
                (
                    pair::pair_with_timeout(
                        endpoint.insert(bound),
                        &code,
                        &device_name,
                        limit,
                        move || home.pairing_sent(attempt),
                    )
                    .await,
                    false,
                )
            }
            Err(error) => (Err(error), true),
        };
        if self.pair_attempt.load(Ordering::SeqCst) != attempt {
            tracing::info!("a newer pairing started, dropping this one's result");
            if let Some(endpoint) = endpoint {
                endpoint.close().await;
            }
            return;
        }
        let (status, text) = match outcome {
            // 管理员同意时服务端直接回 `Paired`；真收到 `Approved` 说明设备已登记，照它接上。
            Ok(PairResponse::Paired)
            | Ok(PairResponse::Joining {
                outcome: JoinOutcome::Approved,
                ..
            }) => {
                tracing::info!(server = %code.server_id.fmt_short(), "paired with the home server");
                if let Some(endpoint) = endpoint.take() {
                    endpoint.close().await;
                }
                match self.connect(&ticket(&code, &device_name)) {
                    Ok(()) => (Some(PairingStatus::Paired), None),
                    Err(error) => {
                        let diagnostic = super::super::failure::redact(&code, &error.to_string());
                        let text = PairingText::Setup;
                        let status = PairingStatus::Failed {
                            reason: PairingFailure::Upstream,
                            message: text.render(lang),
                            diagnostic: Some(diagnostic),
                        };
                        (Some(status), Some(text))
                    }
                }
            }
            Ok(PairResponse::Joining {
                outcome,
                role,
                invited_by,
            }) => {
                tracing::info!(?outcome, "the home server answered the join request");
                (Some(joining(outcome, role.as_ref(), invited_by)), None)
            }
            Ok(PairResponse::Rejected { reason, message }) => {
                let diagnostic = super::super::failure::redact(&code, &message);
                tracing::info!(?reason, "the home server rejected pairing: {diagnostic}");
                let text = PairingText::Rejected(reason);
                let status = PairingStatus::Failed {
                    reason: rejected(reason),
                    message: text.render(lang),
                    diagnostic: (!diagnostic.is_empty()).then_some(diagnostic),
                };
                (Some(status), Some(text))
            }
            Err(error) => {
                let elapsed = started.elapsed();
                let text = PairingText::Transport {
                    reason: super::super::failure::pairing_reason_key(&error, bind_failed),
                    elapsed,
                    limit,
                };
                let failure = super::super::failure::pairing(
                    &code,
                    lang,
                    elapsed,
                    limit,
                    &error,
                    bind_failed,
                );
                tracing::info!(?elapsed, "pairing failed");
                (Some(failure), Some(text))
            }
        };
        self.finish_pairing(attempt, status, text, lang);
        // QUIC draining can take seconds after the exchange deadline; it must not delay the visible result.
        if let Some(endpoint) = endpoint {
            endpoint.close().await;
        }
    }
}

impl HomeLink {
    /// 配对码整段交出：进度翻到“等服务器确认”。只翻还认自己这一次的，不碰后来又起的配对。
    pub(super) fn pairing_sent(&self, attempt: u64) {
        let mut state = self
            .pairing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.pair_attempt.load(Ordering::SeqCst) == attempt
            && let Some(progress) = state.progress.as_mut()
        {
            progress.stage = PairingStage::Confirming;
        }
    }

    /// 绑定本机的 endpoint：到 `timeout`（不长于交换的时限）还没回来就换一次新的绑定，最多 [`PAIR_BIND_ATTEMPTS`] 次。
    /// 卡死的绑定事后从不回来（`bind.rs` 的说明），重试比把时限放长有用。
    async fn bind_for_pairing(
        self: &Arc<Self>,
        code: &PairingCode,
        lang: Lang,
        timeout: Duration,
    ) -> Result<iroh::Endpoint, TunnelError> {
        let mut tries = 0;
        loop {
            tries += 1;
            match self
                .bind_endpoint(&code.relays, usize::MAX, lang, timeout)
                .await
            {
                Ok(endpoint) => return Ok(endpoint),
                Err(BindError::Failed(reason)) => {
                    return Err(TunnelError::TransportUnavailable { reason });
                }
                Err(BindError::TimedOut) if tries < PAIR_BIND_ATTEMPTS => {
                    tracing::warn!(
                        tries,
                        "pairing: binding the endpoint timed out, binding again"
                    );
                }
                Err(BindError::TimedOut) => {
                    return Err(TunnelError::TransportUnavailable {
                        reason: format!("endpoint binding exceeded {timeout:?}"),
                    });
                }
            }
        }
    }
}
