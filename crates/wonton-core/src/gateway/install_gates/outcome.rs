//! 门槛的结果和怎么收：等卡片的结果，拒绝按 403、过期按 408，文字按请求的语言。

use axum::response::Response;
use hyper::StatusCode;
use tokio::sync::oneshot;
use wonton_protocol::PERMISSION_REQUIRED;

use super::super::api::error_response;
use crate::l10n;
use crate::plugin::languages::Languages;

pub(crate) enum GateOutcome<R> {
    /// 卡片在后台等管理员；断开连接不影响它。等回来的值已经是
    /// [`Outcome`]：调用方以 `GateOutcome<Outcome<…>>` 收结果。
    Wait(oneshot::Receiver<R>),
    Stop(Response),
}

pub(crate) enum Outcome<R> {
    Done(R),
    Rejected,
    Expired,
    Unavailable(String),
}

/// 已经在 [`GateOutcome::Wait`] 里的结果怎么收：等到的按结果返回，拒绝按 403、过期按 408，文字按请求的语言。
#[expect(
    clippy::result_large_err,
    reason = "网关的错误响应都是同一个大小，这条函数不做拆分"
)]
pub(crate) async fn settle<R>(
    gate: GateOutcome<Outcome<R>>,
    action: &str,
    langs: &Languages,
) -> Result<R, Response> {
    match gate {
        GateOutcome::Wait(waited) => match waited.await {
            Ok(Outcome::Done(result)) => Ok(result),
            Ok(Outcome::Rejected) => Err(error_response(
                StatusCode::FORBIDDEN,
                PERMISSION_REQUIRED,
                &l10n::text(
                    langs,
                    "gateway-install-rejected",
                    &[("action", action.into())],
                ),
            )),
            Ok(Outcome::Unavailable(message)) => Err(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "confirmation_unavailable",
                &message,
            )),
            _ => Err(error_response(
                StatusCode::REQUEST_TIMEOUT,
                "confirmation_expired",
                &l10n::text(
                    langs,
                    "gateway-install-expired",
                    &[("action", action.into())],
                ),
            )),
        },
        GateOutcome::Stop(response) => Err(response),
    }
}

/// 把已经算出的结果包成“立刻就绪”的等待，让调用方一条路收结果。
pub(super) fn ready<R>(result: Outcome<R>) -> oneshot::Receiver<Outcome<R>> {
    let (sent, waited) = oneshot::channel();
    let _ = sent.send(result);
    waited
}
