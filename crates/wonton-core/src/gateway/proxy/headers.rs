use axum::extract::Request;
use axum::response::Response;
use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use hyper::{StatusCode, Uri, Version};

use super::super::WEB_USER_HEADER;
use super::super::pages;
use super::super::session::{is_reserved_cookie, strip_cookies};
use super::Forwarded;
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::upstreams::Endpoint;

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

pub(super) fn is_upgrade(headers: &HeaderMap) -> bool {
    let connection_upgrade = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|t| t.trim().eq_ignore_ascii_case("upgrade"));
    connection_upgrade && headers.contains_key(header::UPGRADE)
}

/// 去掉逐跳头（包括 `Connection` 里列出的头）。升级请求保留 `Connection: upgrade` 和 `Upgrade`。
pub(super) fn strip_hop_by_hop(headers: &mut HeaderMap, keep_upgrade: bool) {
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

/// 转发出去的请求：重建 URI、剥掉逐跳头、保留 Cookie 和客户端伪造的转发头，写上真实的来源和地址。
pub(super) fn build_outbound(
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

/// 插件声明跨源隔离时覆盖上游的同名头；核心和其他上游不调用这个函数。
pub(crate) fn add_document_isolation_policy(response: &mut Response) {
    response
        .headers_mut()
        .insert(DOCUMENT_ISOLATION_POLICY, ISOLATION_POLICY);
}
