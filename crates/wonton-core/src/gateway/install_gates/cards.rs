//! 发卡给管理员并在后台等回答。

use std::sync::Arc;

use axum::Extension;
use axum::response::Response;
use hyper::HeaderMap;
use tokio::sync::oneshot;

use super::super::api::acted_by;
use super::super::pages::ERROR_HEADER;
use super::super::{Gateway, TunnelPeer};
use super::outcome::{GateOutcome, Outcome};
use crate::l10n;
use crate::mcp::{Draft, Refusal};

/// `AskAdmin` 的等待：卡片在后台等管理员，拒绝和过期按 [`Outcome`] 送回；批准了执行 `run`。
pub(super) fn ask_admin<R, F, Fut>(
    gateway: &Arc<Gateway>,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
    draft: Draft,
    run: F,
) -> GateOutcome<Outcome<R>>
where
    R: Send + 'static,
    F: FnOnce(Arc<Gateway>) -> Fut + Send + 'static,
    Fut: Future<Output = R> + Send,
{
    let bus = gateway
        .mcp
        .as_ref()
        .expect("调用方已判过有总线")
        .bus
        .clone();
    let identity = acted_by(gateway, peer.as_ref(), headers);
    let gateway = Arc::clone(gateway);
    let (sent, waited) = oneshot::channel();
    tokio::spawn(async move {
        let outcome = match bus.ask_plugin_admin(identity, draft).await {
            Ok(_) => Outcome::Done(run(gateway).await),
            Err(Refusal::Rejected) => Outcome::Rejected,
            Err(Refusal::Unavailable(message)) => Outcome::Unavailable(message),
            Err(_) => Outcome::Expired,
        };
        let _ = sent.send(outcome);
    });
    GateOutcome::Wait(waited)
}

fn ask_admin_nvme<F, Fut>(
    gateway: &Arc<Gateway>,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
    (first, second, success, upgrade_id): (Draft, Draft, String, Option<String>),
    run: F,
) -> GateOutcome<Outcome<Response>>
where
    F: FnOnce(Arc<Gateway>) -> Fut + Send + 'static,
    Fut: Future<Output = Response> + Send,
{
    let bus = gateway
        .mcp
        .as_ref()
        .expect("调用方已判过有总线")
        .bus
        .clone();
    let identity = acted_by(gateway, peer.as_ref(), headers);
    let langs = gateway.plugins.owner_languages();
    let gateway = Arc::clone(gateway);
    let (sent, waited) = oneshot::channel();
    tokio::spawn(async move {
        let outcome = match bus.ask_plugin_admin_twice(identity, first, second).await {
            Ok((first, second)) => {
                let response = run(gateway).await;
                let state = if response.status().is_success() {
                    wonton_protocol::ConfirmationState::Succeeded { message: success }
                } else {
                    let status = response.status().to_string();
                    let kind = response
                        .headers()
                        .get(ERROR_HEADER)
                        .and_then(|value| value.to_str().ok())
                        .unwrap_or("http_error");
                    let message = if let Some(id) = &upgrade_id {
                        l10n::text(
                            &langs,
                            "chat-update-failed",
                            &[
                                ("id", id.as_str().into()),
                                ("kind", kind.into()),
                                ("error", status.as_str().into()),
                            ],
                        )
                    } else {
                        l10n::text(
                            &langs,
                            "chat-install-failed",
                            &[("kind", kind.into()), ("error", status.as_str().into())],
                        )
                    };
                    wonton_protocol::ConfirmationState::Failed { message }
                };
                bus.confirmations().finish(first, state.clone()).await;
                bus.confirmations().finish(second, state).await;
                Outcome::Done(response)
            }
            Err(Refusal::Rejected) => Outcome::Rejected,
            Err(Refusal::Unavailable(message)) => Outcome::Unavailable(message),
            Err(_) => Outcome::Expired,
        };
        let _ = sent.send(outcome);
    });
    GateOutcome::Wait(waited)
}

/// 发卡：选了 NVMe 或有最高级权限时两张都要批（ADR-0036），否则一张。
pub(super) fn send_cards<F, Fut>(
    gateway: &Arc<Gateway>,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
    (first, second, success, upgrade_id): (Draft, Option<Draft>, String, Option<String>),
    run: F,
) -> GateOutcome<Outcome<Response>>
where
    F: FnOnce(Arc<Gateway>) -> Fut + Send + 'static,
    Fut: Future<Output = Response> + Send,
{
    match second {
        Some(second) => ask_admin_nvme(
            gateway,
            peer,
            headers,
            (first, second, success, upgrade_id),
            run,
        ),
        None => ask_admin(gateway, peer, headers, first, run),
    }
}
