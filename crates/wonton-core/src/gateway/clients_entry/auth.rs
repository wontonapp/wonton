use axum::extract::Request;
use axum::response::Response;
use hyper::StatusCode;
use hyper::header::{self, HeaderValue};
use tokio::sync::watch;

use super::super::{Gateway, pages};
use super::errors::{deny, plugin_unavailable};
use crate::clients::gateway_auth::{self, Attempt};
use crate::entry_haproxy::model::AUTH_FAILURE_HEADER;
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manager::Route;

/// `auth` 的验证（ADR-0021「专用密码」、ADR-0022）：`gateway` 用 Basic/Bearer 对专用密码（C16），
/// `credentials` 在应用里验证，`app` 先过 `setup_done`，注册没完成 409，查不出 503。
#[allow(clippy::result_large_err)] // 网关的错误响应直接回给 HTTP 层。
pub(super) async fn auth_reject(
    gateway: &Gateway,
    route: &Route,
    clients: &crate::plugin::manager::ClientsRoute,
    req: &mut Request,
    langs: &Languages,
    format: pages::Format,
) -> Result<Option<EntryPass>, Response> {
    if clients.http.auth.gateway.is_some() {
        return gateway_authenticate(gateway, route, req, langs, format);
    }
    if clients.http.auth.credentials.is_some() {
        // 密码库打不开是 503；还没成功发过密码才是 409 等 App 里签发（ADR-0021「专用密码」）。
        let Some(store) = &gateway.plugins.client_passwords else {
            return Err(plugin_unavailable(route, langs, format));
        };
        if !gateway.plugins.credentials_ready(&route.id) {
            return Err(pages::error(
                StatusCode::CONFLICT,
                "conflict",
                &l10n::text(langs, "gateway-entry-credentials-not-issued", &[]),
                langs,
                format,
            ));
        }
        return match gateway_auth::parse_password(req.headers()) {
            Attempt::Missing => Err(denied(langs, format, false)),
            Attempt::Invalid => Err(denied(langs, format, true)),
            Attempt::Password(value) => {
                let matched = store
                    .match_password(route.id.as_str(), &value)
                    .map_err(|error| {
                        tracing::error!(plugin = %route.id, "读专用密码库失败：{error}");
                        plugin_unavailable(route, langs, format)
                    })?;
                let Some((snapshot, revoke)) = matched else {
                    return Err(denied(langs, format, true));
                };
                match gateway.plugins.verify_password(&route.id, &snapshot).await {
                    // 应用自己的验证命令通过；Authorization 原样留给应用。
                    crate::clients::credentials::Verify::Valid => Ok(Some(EntryPass {
                        revoke,
                        headers: Vec::new(),
                    })),
                    crate::clients::credentials::Verify::Invalid => {
                        Err(denied(langs, format, true))
                    }
                    crate::clients::credentials::Verify::Unknown => {
                        Err(plugin_unavailable(route, langs, format))
                    }
                }
            }
        };
    }
    // 清单校验保证三种验证方式恰好一种；`gateway` 和 `credentials` 上面已处理，剩下的是 `app`。
    use crate::plugin::clients_entry::SetupCheck;
    match gateway
        .plugins
        .clients_setup_done(&route.id, clients, gateway.notices.as_ref())
        .await
    {
        SetupCheck::Done => Ok(None),
        SetupCheck::Unavailable => Err(plugin_unavailable(route, langs, format)),
        SetupCheck::Pending => Err(deny(
            StatusCode::CONFLICT,
            "setup_pending",
            "gateway-entry-setup-pending",
            langs,
            format,
        )),
        SetupCheck::Undetermined(stderr) => {
            // 匿名访客只看到通用类别；执行错误（stderr、Docker 错误）写服务器日志（review
            // P0-4：入口的执行错误不能离开已鉴权的管理面）。主人管理接口还没有读它的视图，
            // 日志是目前的完整来源，PR 里写明。
            tracing::error!(plugin = %route.id, "{stderr}");
            Err(plugin_unavailable(route, langs, format))
        }
    }
}

/// 通过验证后带给转发层的：吊销守卫和按清单模板代加的身份头。
pub(super) struct EntryPass {
    pub(super) revoke: watch::Receiver<bool>,
    pub(super) headers: Vec<(hyper::header::HeaderName, hyper::header::HeaderValue)>,
}

/// `auth: gateway` 的验证（ADR-0021「接口」「防暴力破解」）：只认 Basic（用户名是主人的用户名）
/// 和 Bearer，密码只在核心里比对。没带凭据的质询是 DAV、Git 客户端的第一步，不算验证失败、
/// 不加计数头；带了但不对的 401 带 `X-Wonton-Auth-Failure`，由入口容器计数（没有全局失败上限）。
/// Authorization 在这里删掉，代加的身份头由 [`super::dispatch::dispatch`] 在剥头之后注入。
#[allow(clippy::result_large_err)] // 同上：错误响应直接回给 HTTP 层。
fn gateway_authenticate(
    gateway: &Gateway,
    route: &Route,
    req: &mut Request,
    langs: &Languages,
    format: pages::Format,
) -> Result<Option<EntryPass>, Response> {
    let Some(store) = &gateway.plugins.client_passwords else {
        return Err(plugin_unavailable(route, langs, format));
    };
    let username = gateway.plugins.owner_username();
    match gateway_auth::parse_authorization(req.headers(), &username) {
        Attempt::Missing => Err(denied(langs, format, false)),
        Attempt::Invalid => Err(denied(langs, format, true)),
        Attempt::Password(value) => {
            let revoke = match store.authenticate(route.id.as_str(), &value) {
                Ok(Some(revoke)) => revoke,
                Ok(None) => return Err(denied(langs, format, true)),
                Err(error) => {
                    tracing::error!(plugin = %route.id, "读专用密码库失败：{error}");
                    return Err(plugin_unavailable(route, langs, format));
                }
            };
            // 比对通过也删：密码不离开核心，不冒充别的身份。
            req.headers_mut().remove(header::AUTHORIZATION);
            let headers = gateway
                .plugins
                .gateway_auth_headers(&route.id, true)
                .map_err(|error| {
                    tracing::error!(plugin = %route.id, "代加身份头失败：{error}");
                    plugin_unavailable(route, langs, format)
                })?;
            Ok(Some(EntryPass { revoke, headers }))
        }
    }
}

/// 401 + `WWW-Authenticate: Basic`；`counted` 的还给入口容器带计数头。
fn denied(langs: &Languages, format: pages::Format, counted: bool) -> Response {
    let mut response = pages::error(
        StatusCode::UNAUTHORIZED,
        "unauthenticated",
        &l10n::text(langs, "gateway-entry-auth-required", &[]),
        langs,
        format,
    );
    response.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static("Basic realm=\"wonton\""),
    );
    if counted {
        response
            .headers_mut()
            .insert(AUTH_FAILURE_HEADER, HeaderValue::from_static("1"));
    }
    response
}
