use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::response::{IntoResponse, Response};
use hyper::StatusCode;

use super::super::pages;
use super::cancel::{Cancel, cancelled_body, revoked_response};
use super::error::ForwardError;
use super::headers::{build_outbound, is_upgrade, strip_hop_by_hop};
use super::target::{Forwarded, Target};
use super::transport::{copy_upgraded, send_upstream};
use crate::http::{HttpClient, HttpError};
use crate::plugin::languages::Languages;

const RESPONSE_HEADER_DEADLINE: Duration = Duration::from_secs(120);

pub async fn forward(
    http: &HttpClient,
    target: Target<'_>,
    req: Request,
    fwd: Forwarded<'_>,
    langs: &Languages,
) -> Response {
    forward_with_deadline(http, target, req, fwd, RESPONSE_HEADER_DEADLINE, langs).await
}

/// 同 [`forward`]，期限由调用方指定（测试用短期限），失败回错误响应（形状按请求的 `Accept`）。
pub(crate) async fn forward_with_deadline(
    http: &HttpClient,
    target: Target<'_>,
    req: Request,
    fwd: Forwarded<'_>,
    limit: Duration,
    langs: &Languages,
) -> Response {
    let name = target.name;
    let format = pages::Format::of(req.headers());
    match forward_with_limit(http, target, req, fwd, limit, langs).await {
        Ok(response) => response,
        Err(error) => error.response(name, langs, format),
    }
}

/// 同 [`forward`]，失败时把原因交给调用方，由它按自己的格式回错误。
pub async fn forward_or(
    http: &HttpClient,
    target: Target<'_>,
    req: Request,
    fwd: Forwarded<'_>,
    langs: &Languages,
) -> Result<Response, ForwardError> {
    forward_with_limit(http, target, req, fwd, RESPONSE_HEADER_DEADLINE, langs).await
}

pub(super) async fn forward_with_limit(
    http: &HttpClient,
    target: Target<'_>,
    mut req: Request,
    fwd: Forwarded<'_>,
    limit: Duration,
    langs: &Languages,
) -> Result<Response, ForwardError> {
    let cancel = req
        .extensions()
        .get::<super::super::sharing::AccessGuard>()
        .cloned()
        .map(Cancel::Share)
        .or_else(|| req.extensions().get::<Cancel>().cloned());
    let upgrade = is_upgrade(req.headers());
    let client_upgrade = upgrade.then(|| hyper::upgrade::on(&mut req));
    let limit = response_header_deadline(&req, upgrade, limit);
    let format = pages::Format::of(req.headers());
    let outbound = match build_outbound(req, target.endpoint, fwd, upgrade, langs, format) {
        Ok(outbound) => outbound,
        Err(response) => return Ok(*response),
    };
    let sent = if let Some(cancel) = &cancel {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => return Ok(revoked_response(cancel, langs, format)),
            result = send_upstream(http, target.endpoint, outbound, limit) => result,
        }
    } else {
        send_upstream(http, target.endpoint, outbound, limit).await
    };
    let mut response = match sent {
        Ok(response) => response,
        Err(e @ HttpError::ResponseHeadersTimeout(_)) => {
            tracing::warn!(target = target.name, error = %e, "上游响应头超时");
            return Err(ForwardError::HeaderTimeout);
        }
        Err(e @ HttpError::SystemResolution { .. }) => {
            tracing::warn!(target = target.name, error = %e, "系统服务解析到核心网络外，拒绝连接");
            return Err(ForwardError::SystemResolution(e.to_string()));
        }
        Err(e) => {
            tracing::warn!(target = target.name, error = %e, "上游不可达");
            return Err(ForwardError::Unreachable(e.to_string()));
        }
    };
    if response.status() == StatusCode::SWITCHING_PROTOCOLS
        && let Some(client_upgrade) = client_upgrade
    {
        let upstream_upgrade = hyper::upgrade::on(&mut response);
        tokio::spawn(copy_upgraded(client_upgrade, upstream_upgrade, cancel));
        let (mut parts, _) = response.into_parts();
        strip_hop_by_hop(&mut parts.headers, true);
        return Ok(Response::from_parts(parts, Body::empty()));
    }
    let (mut parts, body) = response.into_parts();
    strip_hop_by_hop(&mut parts.headers, false);
    let body = match cancel {
        Some(cancel) => cancelled_body(body, cancel),
        None => Body::new(body),
    };
    Ok(Response::from_parts(parts, body).into_response())
}

fn response_header_deadline(req: &Request, upgrade: bool, limit: Duration) -> Option<Duration> {
    let matrix = req.uri().path().starts_with("/_matrix/");
    (!matrix && !upgrade && req.method() != hyper::Method::CONNECT).then_some(limit)
}
