use axum::body::Body;
use axum::response::Response;
use hyper::StatusCode;
use tokio::sync::watch;

use super::super::pages;
use crate::l10n;
use crate::plugin::languages::Languages;

/// 转发途中可以撤销的访问：share 收回和客户端入口的开关关闭
/// （ADR-0021，[`crate::clients::state`]）共用一个形状——置位就断，已升级的连接立即断。
#[derive(Clone)]
pub(crate) enum Cancel {
    Share(super::super::sharing::AccessGuard),
    /// 入口开关：`true` 是已关。
    Entry(watch::Receiver<bool>),
    /// 两个独立的 watch 守卫；任一置位都撤销。
    Both {
        entry: watch::Receiver<bool>,
        password: watch::Receiver<bool>,
    },
    /// 访客链接被收回或过期、入口开关关闭：两个原因都断，页面各回各的 403。
    Guest {
        entry: watch::Receiver<bool>,
        guest: watch::Receiver<bool>,
    },
}

impl Cancel {
    pub(in crate::gateway) async fn cancelled(&self) {
        match self {
            Self::Share(guard) => guard.cancelled().await,
            Self::Entry(receiver) => wait_for_revoke(receiver).await,
            Self::Both { entry, password } => {
                tokio::select! {
                    _ = wait_for_revoke(entry) => {},
                    _ = wait_for_revoke(password) => {},
                }
            }
            Self::Guest { entry, guest } => {
                tokio::select! {
                    _ = wait_for_revoke(entry) => {},
                    _ = wait_for_revoke(guest) => {},
                }
            }
        }
    }
}

async fn wait_for_revoke(receiver: &watch::Receiver<bool>) {
    let mut receiver = receiver.clone();
    if *receiver.borrow_and_update() {
        return;
    }
    while receiver.changed().await.is_ok() {
        if *receiver.borrow_and_update() {
            return;
        }
    }
}

/// 检查之后、发出去之前访问被撤销：按最具体的撤销原因返回响应。
pub(super) fn revoked_response(
    cancel: &Cancel,
    langs: &Languages,
    format: pages::Format,
) -> Response {
    match cancel {
        Cancel::Share(_) => super::super::sharing::refused(
            wonton_protocol::GatewayRefusal::ShareRevoked,
            langs,
            format,
        ),
        Cancel::Both { entry, .. } if *entry.borrow() => pages::error(
            StatusCode::FORBIDDEN,
            "entry_closed",
            &l10n::text(langs, "gateway-entry-closed", &[]),
            langs,
            format,
        ),
        Cancel::Both { password, .. } if *password.borrow() => pages::error(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            &l10n::text(langs, "gateway-entry-auth-revoked", &[]),
            langs,
            format,
        ),
        Cancel::Guest { guest, .. } if *guest.borrow() => pages::error(
            StatusCode::FORBIDDEN,
            "entry_closed",
            &l10n::text(langs, "gateway-guest-invalid", &[]),
            langs,
            format,
        ),
        Cancel::Guest { .. } => pages::error(
            StatusCode::FORBIDDEN,
            "entry_closed",
            &l10n::text(langs, "gateway-entry-closed", &[]),
            langs,
            format,
        ),
        Cancel::Entry(_) | Cancel::Both { .. } => pages::error(
            StatusCode::FORBIDDEN,
            "entry_closed",
            &l10n::text(langs, "gateway-entry-closed", &[]),
            langs,
            format,
        ),
    }
}

/// 响应体上挂撤销：置位后立刻断，后面的帧不再转发（share 收回、入口开关关闭共用）。
pub(super) fn cancelled_body(body: hyper::body::Incoming, cancel: Cancel) -> Body {
    use http_body_util::BodyExt;
    let frames = futures_util::stream::unfold(
        (body, cancel, false),
        |(mut body, cancel, stopped)| async move {
            if stopped {
                return None;
            }
            let next = tokio::select! {
                biased;
                _ = cancel.cancelled() => Some(Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionAborted, "access revoked",
                ))),
                frame = body.frame() => frame.map(|frame| frame.map_err(std::io::Error::other)),
            };
            next.map(|frame| {
                let stopped = frame.is_err();
                (frame, (body, cancel, stopped))
            })
        },
    );
    Body::new(http_body_util::StreamBody::new(frames))
}
