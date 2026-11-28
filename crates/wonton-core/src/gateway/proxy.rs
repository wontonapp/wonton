//! 反向代理：把已鉴权的请求转发给插件或身份提供方，支持 WebSocket 等协议升级。

use std::{net::SocketAddr, time::Duration};

use axum::body::Body;
use axum::extract::Request;
use axum::response::{IntoResponse, Response};
use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use hyper::{StatusCode, Uri, Version};
use hyper_util::rt::TokioIo;

use tokio::net::UnixStream;
use tokio::sync::watch;

use super::WEB_USER_HEADER;
use super::pages;
use super::session::{is_reserved_cookie, strip_cookies};
use crate::http::{
    HttpClient, HttpError,
    deadline::{FlushIo, ResponseDeadline},
};
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::upstreams::Endpoint;

const RESPONSE_HEADER_DEADLINE: Duration = Duration::from_secs(120);
const DOCUMENT_ISOLATION_POLICY: HeaderName = HeaderName::from_static("document-isolation-policy");
const ISOLATION_POLICY: HeaderValue = HeaderValue::from_static("isolate-and-credentialless");

const HOP_BY_HOP: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// 客户端伪造的转发头和内部头一律丢弃，由网关重新设置。
const UNTRUSTED: &[&str] = &[
    "forwarded",
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-proto",
    "x-forwarded-port",
    "x-real-ip",
    WEB_USER_HEADER,
];

/// 转发目标：内网地址或 unix 套接字，以及出错时给用户看的名称。
pub struct Target<'a> {
    pub endpoint: &'a Endpoint,
    pub name: &'a str,
}

pub struct Forwarded<'a> {
    pub client: Option<SocketAddr>,
    pub scheme: &'a str,
    /// 插件网页的打开者（ADR-0045 第 6 节），`Build` 时覆盖客户端带的同名头。
    pub web_user: Option<&'a str>,
    /// `clients.http.single_host` 的规范对外地址：`Host` 和 `X-Forwarded-Proto` 按它改写，
    /// 原 `Host` 进 `X-Forwarded-Host`（ADR-0089 第 5 节）。
    pub external_url: Option<&'a str>,
}

/// 转发途中可以撤销的访问：share 收回和客户端入口的开关关闭
/// （ADR-0021，[`crate::clients::state`]）共用一个形状——置位就断，已升级的连接立即断。
#[derive(Clone)]
pub(crate) enum Cancel {
    Share(super::sharing::AccessGuard),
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
    pub(super) async fn cancelled(&self) {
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

fn is_upgrade(headers: &HeaderMap) -> bool {
    let connection_upgrade = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|t| t.trim().eq_ignore_ascii_case("upgrade"));
    connection_upgrade && headers.contains_key(header::UPGRADE)
}

/// 去掉逐跳头（包括 `Connection` 里列出的头）。升级请求保留 `Connection: upgrade` 和 `Upgrade`。
fn strip_hop_by_hop(headers: &mut HeaderMap, keep_upgrade: bool) {
    let listed: Vec<HeaderName> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(|t| HeaderName::from_bytes(t.trim().as_bytes()).ok())
        .collect();
    let upgrade = headers.get(header::UPGRADE).cloned();
    for name in listed {
        headers.remove(name);
    }
    for name in HOP_BY_HOP {
        headers.remove(*name);
    }
    if keep_upgrade && let Some(upgrade) = upgrade {
        headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        headers.insert(header::UPGRADE, upgrade);
    }
}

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

/// 上游转发失败的原因：给调用方按自己的格式回错误（比如 Matrix 的 JSON），不在转发层拼响应。
#[derive(Debug)]
pub enum ForwardError {
    /// 连不上上游，或请求发不出去。
    Unreachable(String),
    SystemResolution(String),
    /// 请求体发完后，上游迟迟没有回响应头。
    HeaderTimeout,
}

impl ForwardError {
    pub(super) fn response(self, name: &str, langs: &Languages, format: pages::Format) -> Response {
        match self {
            Self::SystemResolution(e) => pages::error(
                StatusCode::BAD_GATEWAY,
                "upstream_unreachable",
                &e,
                langs,
                format,
            ),
            Self::Unreachable(e) => pages::error(
                StatusCode::BAD_GATEWAY,
                "upstream_unreachable",
                &l10n::text(
                    langs,
                    "gateway-upstream-unreachable",
                    &[("name", name.into()), ("error", e.as_str().into())],
                ),
                langs,
                format,
            ),
            Self::HeaderTimeout => pages::error(
                StatusCode::GATEWAY_TIMEOUT,
                "upstream_timeout",
                &l10n::text(langs, "gateway-upstream-timeout", &[("name", name.into())]),
                langs,
                format,
            ),
        }
    }
}

impl std::fmt::Display for ForwardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(e) | Self::SystemResolution(e) => f.write_str(e),
            Self::HeaderTimeout => f.write_str("迟迟没有回应（超过响应头期限）"),
        }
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

async fn forward_with_limit(
    http: &HttpClient,
    target: Target<'_>,
    mut req: Request,
    fwd: Forwarded<'_>,
    limit: Duration,
    langs: &Languages,
) -> Result<Response, ForwardError> {
    let cancel = req
        .extensions()
        .get::<super::sharing::AccessGuard>()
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

/// 检查之后、发出去之前访问被撤销：按最具体的撤销原因返回响应。
fn revoked_response(cancel: &Cancel, langs: &Languages, format: pages::Format) -> Response {
    match cancel {
        Cancel::Share(_) => {
            super::sharing::refused(wonton_protocol::GatewayRefusal::ShareRevoked, langs, format)
        }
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

/// 转发出去的请求：重建 URI、剥掉逐跳头、保留 Cookie 和客户端伪造的转发头，写上真实的来源和地址。
fn build_outbound(
    req: Request,
    endpoint: &Endpoint,
    fwd: Forwarded<'_>,
    upgrade: bool,
    langs: &Languages,
    format: pages::Format,
) -> Result<Request, Box<Response>> {
    let (mut parts, body) = req.into_parts();
    let path = parts
        .uri
        .path_and_query()
        .map_or("/", |p| p.as_str())
        .to_owned();
    let uri = match endpoint {
        Endpoint::Tcp(authority) => format!("http://{authority}{path}").parse::<Uri>(),
        Endpoint::Unix(_) => path.parse::<Uri>(),
    };
    let Ok(uri) = uri else {
        return Err(Box::new(pages::error(
            StatusCode::BAD_REQUEST,
            "invalid_input",
            &l10n::text(langs, "gateway-invalid-path", &[]),
            langs,
            format,
        )));
    };
    let host = parts.headers.get(header::HOST).cloned();
    strip_hop_by_hop(&mut parts.headers, upgrade);
    strip_cookies(&mut parts.headers, is_reserved_cookie);
    for name in UNTRUSTED {
        parts.headers.remove(*name);
    }
    if let Some(id) = fwd.web_user
        && let Ok(value) = HeaderValue::from_str(id)
    {
        parts.headers.insert(WEB_USER_HEADER, value);
    }
    if let Some(client) = fwd.client
        && let Ok(ip) = HeaderValue::from_str(&client.ip().to_string())
    {
        parts.headers.insert("x-forwarded-for", ip.clone());
        parts.headers.insert("x-real-ip", ip);
    }
    if let Some(host) = host {
        parts.headers.insert("x-forwarded-host", host);
    }
    // `single_host`：Host 和协议换成规范对外地址，原来的 Host 已进了 X-Forwarded-Host。
    let rewritten = fwd
        .external_url
        .and_then(crate::clients::external_url::split);
    if let Some((scheme, authority)) = rewritten {
        if let Ok(host) = HeaderValue::from_str(authority) {
            parts.headers.insert(header::HOST, host);
        }
        if let Ok(proto) = HeaderValue::from_str(scheme) {
            parts.headers.insert("x-forwarded-proto", proto);
        }
    } else if let Ok(proto) = HeaderValue::from_str(fwd.scheme) {
        parts.headers.insert("x-forwarded-proto", proto);
    }
    parts.uri = uri;
    parts.version = Version::HTTP_11;
    Ok(Request::from_parts(parts, body))
}

/// 响应体上挂撤销：置位后立刻断，后面的帧不再转发（share 收回、入口开关关闭共用）。
fn cancelled_body(body: hyper::body::Incoming, cancel: Cancel) -> Body {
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

async fn copy_upgraded(
    client: hyper::upgrade::OnUpgrade,
    upstream: hyper::upgrade::OnUpgrade,
    cancel: Option<Cancel>,
) {
    let copy = async {
        match (client.await, upstream.await) {
            (Ok(client), Ok(upstream)) => {
                let (mut a, mut b) = (TokioIo::new(client), TokioIo::new(upstream));
                let _ = tokio::io::copy_bidirectional(&mut a, &mut b).await;
            }
            (c, u) => tracing::warn!(client = c.is_ok(), upstream = u.is_ok(), "协议升级失败"),
        }
    };
    if let Some(cancel) = cancel {
        tokio::select! { _ = copy => {}, _ = cancel.cancelled() => {} }
    } else {
        copy.await;
    }
}

/// 插件声明跨源隔离时覆盖上游的同名头；核心和其他上游不调用这个函数。
pub(crate) fn add_document_isolation_policy(response: &mut Response) {
    response
        .headers_mut()
        .insert(DOCUMENT_ISOLATION_POLICY, ISOLATION_POLICY);
}

fn response_header_deadline(req: &Request, upgrade: bool, limit: Duration) -> Option<Duration> {
    let matrix = req.uri().path().starts_with("/_matrix/");
    (!matrix && !upgrade && req.method() != hyper::Method::CONNECT).then_some(limit)
}

async fn send_upstream(
    http: &HttpClient,
    endpoint: &Endpoint,
    request: Request,
    limit: Option<Duration>,
) -> Result<hyper::Response<hyper::body::Incoming>, HttpError> {
    match endpoint {
        Endpoint::Tcp(_) => http.send_forwarded(request, limit).await,
        // unix 套接字每条请求一条连接，没有复用的连接可死。
        Endpoint::Unix(socket) => unix_send(socket, request, limit).await,
    }
}

/// 响应活着时保住连接：删掉它 hyper 会在响应流完之前就关连接，流式响应和协议升级会被切断。
#[derive(Clone)]
struct KeepAlive(
    #[allow(dead_code)]
    std::sync::Arc<std::sync::Mutex<hyper::client::conn::http1::SendRequest<Body>>>,
);

/// 经 unix 套接字发一个请求。连接只给这一个请求用；响应体读完、连接任务结束。
pub(super) async fn unix_send(
    socket: &std::path::Path,
    request: Request<Body>,
    limit: Option<Duration>,
) -> Result<hyper::Response<hyper::body::Incoming>, HttpError> {
    let stream = UnixStream::connect(socket).await.map_err(|e| {
        // 路径超过 sun_path 上限时 std 在连接前就报 InvalidInput；内核侧的 ENAMETOOLONG（Linux errno 36）一并认。
        let too_long = e.kind() == std::io::ErrorKind::InvalidInput || e.raw_os_error() == Some(36);
        HttpError::Connect(if too_long {
            format!(
                "unix 套接字的路径太长放不下（{}：{} 字节，上限 {} 字节）：把 WONTON_RELAY_DIR 换到短一点的目录",
                socket.display(),
                socket.as_os_str().len(),
                crate::plugin::host_relay::MAX_SOCKET_PATH
            )
        } else {
            format!("连不上 {}：{e}", socket.display())
        })
    })?;
    let io = FlushIo::new(TokioIo::new(stream));
    let (request, deadline) = match limit {
        Some(limit) => {
            let (request, deadline) = ResponseDeadline::unix(request, io.flushed.clone(), limit);
            (request, Some((deadline, limit)))
        }
        None => (request, None),
    };
    let (mut sender, connection) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| HttpError::Connect(e.to_string()))?;
    let connection = connection.with_upgrades();
    tokio::spawn(async move {
        if let Err(e) = connection.await {
            tracing::warn!(error = %e, "unix 上游连接结束");
        }
    });
    let sending = async {
        sender
            .send_request(request)
            .await
            .map_err(|e| HttpError::Connect(e.to_string()))
    };
    let mut response = match deadline {
        Some((deadline, limit)) => {
            deadline
                .wait(sending, HttpError::ResponseHeadersTimeout(limit))
                .await?
        }
        None => sending.await?,
    };
    response
        .extensions_mut()
        .insert(KeepAlive(std::sync::Arc::new(std::sync::Mutex::new(
            sender,
        ))));
    Ok(response)
}

#[cfg(test)]
mod tests;
