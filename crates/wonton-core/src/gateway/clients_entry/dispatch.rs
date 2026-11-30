use axum::extract::Request;
use axum::response::Response;
use hyper::StatusCode;

use super::super::guest_entry;
use super::super::{Gateway, api, pages};
use super::errors::{deny, entry_closed, unavailable};
use super::forward::admit_and_forward;
use super::host::{entry_header_matches, misdirected};
use crate::clients::path_rules::{self, PathRules};
use crate::clients::state::Kind;
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manager::Route;

pub(in crate::gateway) async fn dispatch(
    gateway: &Gateway,
    req: Request,
    label: String,
    kind: Kind,
) -> Response {
    let langs = api::languages(req.headers());
    let format = pages::Format::of(req.headers());
    // `/_wonton/guest/<令牌>` 和其余的 `/_wonton/` 都归核心、不问开关；访客以外的核心路径还没有页面。
    let guest_path = guest_entry::token(req.uri().path()).is_some();
    if !guest_path && path_rules::is_reserved_path(req.uri().path()) {
        return deny(
            StatusCode::NOT_FOUND,
            "not_found",
            "gateway-not-found",
            &langs,
            format,
        );
    }
    let resolved = match gateway.clients.resolve(&label, kind) {
        Ok(Some(resolved)) => resolved,
        Ok(None) => return misdirected(),
        Err(_) => return unavailable(&langs, format),
    };
    // 入口容器的标记：恰好一个，取值和主机名的形式对得上。放在标签解析之后：不是插件的名字先按
    // 421 拒（和联邦用例对非服务器名的断言一致），是插件的名字才看标记。
    if !entry_header_matches(&req, kind) {
        return deny(
            StatusCode::BAD_REQUEST,
            "invalid_input",
            "gateway-entry-header-invalid",
            &langs,
            format,
        );
    };
    if !resolved.switches.of(kind) || (kind == Kind::Public && !gateway.public_access_enabled()) {
        // 访客链接在入口页面上和失效一样（ADR-0090 第 5 节）。
        return if guest_path {
            guest_entry::invalid(&langs, format, false)
        } else {
            entry_closed(&langs, format)
        };
    }
    let Some(route) = gateway.plugins.route(&resolved.id.slug(), req.uri().path()) else {
        return misdirected();
    };
    route_request(
        gateway, req, resolved, route, kind, guest_path, &langs, format,
    )
    .await
}

/// 标签和开关都过了：路径规则、访客链接、验证和转发。
#[allow(clippy::too_many_arguments)]
async fn route_request(
    gateway: &Gateway,
    req: Request,
    resolved: crate::clients::state::Resolved,
    route: Route,
    kind: Kind,
    guest_path: bool,
    langs: &Languages,
    format: pages::Format,
) -> Response {
    if route.clients.is_none() && !route.guests {
        // 有标签不代表有网页入口：只声明 `clients.tcp` 或根本没声明 `clients` 的插件不通网页。
        return misdirected();
    };
    // 路径按值存：原始路径一路转发，命中 auth_failures 时还要拿它比对。
    let path = req.uri().path().to_owned();
    // 点段在两种入口都拒（ADR-0021「路径怎么匹配」对声明了 public/auth_failures 的入口一致收紧，
    // 局域网的失败计数同样不能被点段绕过）；`public.allow/deny` 仍只限制公网。
    if path_rules::check_dot_segments(&path).is_err() {
        return deny(
            StatusCode::BAD_REQUEST,
            "invalid_input",
            "gateway-invalid-path",
            langs,
            format,
        );
    }
    if guest_path {
        if !route.guests {
            return deny(
                StatusCode::NOT_FOUND,
                "not_found",
                "gateway-not-found",
                langs,
                format,
            );
        }
        // 令牌路径是核心自己的，不受这个入口的 `public` 规则约束；换完 Cookie 的落地请求照常受限。
        return guest_entry::exchange(gateway, req, &resolved.id, langs, format);
    }
    if kind == Kind::Public
        && let Some(response) = public_rules_reject(route.clients.as_ref(), &path, langs, format)
    {
        return response;
    }
    admit_and_forward(gateway, req, resolved, route, &path, langs, format).await
}

/// 公网入口的 `public.allow`/`deny`（局域网入口不受 ADR-0021 的 `public` 限制；点段的检查对
/// 两种入口都在 [`dispatch`] 里执行）。转发给插件的始终是原始路径。
fn public_rules_reject(
    clients: Option<&crate::plugin::manager::ClientsRoute>,
    path: &str,
    langs: &Languages,
    format: pages::Format,
) -> Option<Response> {
    let clients = clients?;
    let rules =
        clients
            .http
            .public
            .as_ref()
            .and_then(|public| match (&public.allow, &public.deny) {
                (Some(paths), _) => Some(PathRules::Allow(paths.clone())),
                (None, Some(paths)) => Some(PathRules::Deny(paths.clone())),
                (None, None) => None,
            });
    let denied = rules.is_some_and(|rules| !path_rules::public_allows(&rules, path));
    denied.then(|| {
        pages::error(
            StatusCode::FORBIDDEN,
            "public_denied",
            &l10n::text(langs, "gateway-entry-public-denied", &[]),
            langs,
            format,
        )
    })
}
