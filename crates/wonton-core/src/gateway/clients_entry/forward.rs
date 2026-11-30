use std::net::{IpAddr, SocketAddr};

use axum::extract::Request;
use axum::response::Response;
use hyper::header::{HeaderMap, HeaderValue};

use super::super::guest_entry;
use super::super::{Gateway, pages, proxy, session};
use super::auth::auth_reject;
use super::errors::{entry_closed, plugin_unavailable};
use crate::clients::path_rules;
use crate::entry_haproxy::model::AUTH_FAILURE_HEADER;
use crate::plugin::languages::Languages;
use crate::plugin::manager::Route;
use crate::plugin::proxy_auth::ProxyAuth;

/// 访客 Cookie 或入口验证通过后转发；两者都没有时，只声明 `webui.guests` 的入口回失效页。
pub(super) async fn admit_and_forward(
    gateway: &Gateway,
    req: Request,
    resolved: crate::clients::state::Resolved,
    route: Route,
    path: &str,
    langs: &Languages,
    format: pages::Format,
) -> Response {
    let mut req = req;
    // 有效的访客 Cookie 且路径在链接范围内：按匿名访客转发，不问密码。
    let guest = match guest_entry::authenticate(gateway, &resolved.id, &req, path) {
        guest_entry::GuestAuth::Guest(guest) => Some(guest),
        guest_entry::GuestAuth::None => None,
    };
    let cancel = match &guest {
        Some(guest) => proxy::Cancel::Guest {
            entry: resolved.revoked.clone(),
            guest: guest.revoke.clone(),
        },
        None => proxy::Cancel::Entry(resolved.revoked.clone()),
    };
    // 规范对外地址只在声明了 `single_host` 时改写 `Host`（ADR-0089 第 5 节）；值在入口快照里算好。
    let external = route
        .clients
        .as_ref()
        .is_some_and(|clients| clients.http.single_host)
        .then_some(resolved.external_url.as_str());
    if let Some(guest) = guest {
        // 访客去应用的网页服务（`webui`）。
        let Some(upstream) = route.upstream.as_ref().filter(|_| route.web_serving) else {
            return plugin_unavailable(&route, langs, format);
        };
        strip_entry_headers(req.headers_mut(), route.proxy.as_deref());
        return forward_to_plugin(
            gateway,
            req,
            &route,
            route.clients.as_ref(),
            upstream,
            cancel,
            path,
            langs,
            format,
            external,
            Some(&guest),
        )
        .await;
    }
    let Some(clients) = &route.clients else {
        // 只声明 `webui.guests`：没有别的认证方式，没有有效 Cookie 就是这个页面。
        return guest_entry::invalid(langs, format, false);
    };
    let Some(upstream) = &clients.upstream else {
        return plugin_unavailable(&route, langs, format);
    };
    let pass = tokio::select! {
        biased;
        _ = cancel.cancelled() => return entry_closed(langs, format),
        result = auth_reject(gateway, &route, clients, &mut req, langs, format) => match result {
            Ok(pass) => pass,
            Err(response) => return response,
        },
    };
    let cancel = pass.as_ref().map_or(cancel, |pass| proxy::Cancel::Both {
        entry: resolved.revoked.clone(),
        password: pass.revoke.clone(),
    });
    strip_entry_headers(req.headers_mut(), route.proxy.as_deref());
    // 代加的身份头在剥头之后注入：插件声明的同名头已删，这里是唯一来源（ADR-0021「接口」）。
    if let Some(pass) = &pass {
        let headers = req.headers_mut();
        for (name, value) in &pass.headers {
            headers.insert(name.clone(), value.clone());
        }
    }
    forward_to_plugin(
        gateway,
        req,
        &route,
        Some(clients),
        upstream,
        cancel,
        path,
        langs,
        format,
        external,
        None,
    )
    .await
}

/// 验证已通过：剥头、代加身份、转发并按入口收尾（Cookie 清洗、失败计数）。
#[allow(clippy::too_many_arguments)]
async fn forward_to_plugin(
    gateway: &Gateway,
    mut req: Request,
    route: &crate::plugin::manager::Route,
    clients: Option<&crate::plugin::manager::ClientsRoute>,
    upstream: &crate::plugin::upstreams::Endpoint,
    cancel: proxy::Cancel,
    path: &str,
    langs: &Languages,
    format: pages::Format,
    external_url: Option<&str>,
    // 这次请求走的访客链接；成功转发后记一次使用。
    used: Option<&crate::clients::guests::Authenticated>,
) -> Response {
    // 入口容器写的真实来源；解析不出就不写，不编一个。
    let client = req
        .headers()
        .get("x-real-ip")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<IpAddr>().ok())
        .map(|ip| SocketAddr::new(ip, 0));
    // 关开关断的是这个入口已有的连接：守卫从这进转发层，已升级的连接立即断。
    req.extensions_mut().insert(cancel);
    let forwarded = proxy::Forwarded {
        web_user: None,
        client,
        scheme: "https",
        external_url,
    };
    let target = proxy::Target {
        endpoint: upstream,
        name: route.id.as_str(),
    };
    let mut response =
        match proxy::forward_or(&gateway.upstream_http, target, req, forwarded, langs).await {
            Ok(response) => response,
            Err(error) => return error.response(route.id.as_str(), langs, format),
        };
    super::super::isolation::sanitize_set_cookies(response.headers_mut());
    mark_auth_failure(&mut response, clients, path);
    if let (Some(store), Some(used)) = (&gateway.plugins.client_guests, used) {
        store.note_used(route.id.as_str(), &used.id);
    }
    response
}

/// 请求里的身份和 Wonton 的头一个不留：`webui.proxy` 声明的头（按 C3 的规范化名字比较，`X_Remote_User`
/// 和 `X-Remote-User` 算同一个）和所有 `X-Wonton-*`。这里没有会话，也绝不代登录。
fn strip_entry_headers(headers: &mut HeaderMap, auth: Option<&ProxyAuth>) {
    let wonton: Vec<String> = headers
        .keys()
        .filter(|name| name.as_str().starts_with("x-wonton-"))
        .map(|name| name.as_str().to_owned())
        .collect();
    for name in wonton {
        // http 的 HeaderMap 上 `remove` 删掉这个名字的全部值：留给插件的必须一个不剩。
        headers.remove(name.as_str());
    }
    let Some(auth) = auth else {
        return;
    };
    let declared: Vec<String> = auth
        .header_names()
        .map(|name| name.as_str().to_owned())
        .collect();
    let mut matching: Vec<String> = headers
        .keys()
        .filter(|header| {
            declared
                .iter()
                .any(|name| path_rules::same_header(name, header.as_str()))
        })
        .map(|header| header.as_str().to_owned())
        .collect();
    matching.sort();
    matching.dedup();
    for name in matching {
        headers.remove(name.as_str());
    }
    let cookies: Vec<String> = auth.cookie_names().map(str::to_owned).collect();
    session::strip_cookies(headers, |name| {
        let name = std::str::from_utf8(name).unwrap_or_default();
        cookies
            .iter()
            .any(|declared| path_rules::same_header(declared, name))
    });
}

/// 响应命中 `auth_failures` 声明的路径和状态码就加计数头，入口容器据此计数并删掉；
/// 插件自己带的这个头先删，冒充不了计数（ADR-0021「公网暴露面」）。
fn mark_auth_failure(
    response: &mut Response,
    clients: Option<&crate::plugin::manager::ClientsRoute>,
    path: &str,
) {
    let status = response.status().as_u16();
    let headers = response.headers_mut();
    headers.remove(AUTH_FAILURE_HEADER);
    let Some(clients) = clients else {
        return;
    };
    let Some(rules) = &clients.http.auth_failures else {
        return;
    };
    let rules: Vec<path_rules::AuthFailureRule> = rules
        .iter()
        .map(|rule| path_rules::AuthFailureRule {
            path: rule.path.clone(),
            status: rule.status.clone(),
        })
        .collect();
    if path_rules::is_auth_failure(&rules, path, status) {
        headers.insert(AUTH_FAILURE_HEADER, HeaderValue::from_static("1"));
    }
}
