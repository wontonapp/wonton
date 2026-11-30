use std::sync::Arc;

use axum::Extension;
use axum::extract::{Form, Query, Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use hyper::{HeaderMap, StatusCode};
use serde::Deserialize;

use crate::l10n;

use super::super::session::{CORE_COOKIE, CORE_TTL, cookies, set_cookie};
use super::super::{Gateway, TunnelPeer, api, isolation, pages, same_origin_path, with_cookie};

/// 插件网页和核心同站，能让浏览器带着核心会话向核心发表单或 `fetch`（比如替主人退出登录）。所以改状态的
/// 请求只接受核心自己的页面发起的。
pub(super) async fn reject_cross_site_writes(
    State(gateway): State<Arc<Gateway>>,
    req: Request,
    next: Next,
) -> Response {
    if isolation::write_allowed(req.method(), req.headers(), &gateway.core_origin()) {
        return next.run(req).await;
    }
    tracing::warn!(method = %req.method(), path = req.uri().path(), "拒绝核心域名上的跨站修改请求");
    let langs = api::languages(req.headers());
    pages::error(
        StatusCode::FORBIDDEN,
        "cross_site",
        &l10n::text(&langs, "gateway-cross-site-write", &[]),
        &langs,
        pages::Format::of(req.headers()),
    )
}

pub(super) async fn home(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
) -> Response {
    let langs = api::languages(&headers);
    match gateway.core_person(peer.map(|Extension(peer)| peer), &headers) {
        Some(person) => pages::status(&person.username, &gateway.plugins.list(), &langs),
        None => pages::login("/", false, &langs),
    }
}

#[derive(Deserialize)]
pub(super) struct NextQuery {
    #[serde(default)]
    next: Option<String>,
}

pub(super) async fn login_page(Query(query): Query<NextQuery>, headers: HeaderMap) -> Response {
    pages::login(
        query.next.as_deref().unwrap_or("/"),
        false,
        &api::languages(&headers),
    )
}

#[derive(Deserialize)]
pub(super) struct LoginForm {
    token: String,
    #[serde(default)]
    next: Option<String>,
}

pub(super) async fn login(
    State(gateway): State<Arc<Gateway>>,
    source: Option<Extension<axum::extract::ConnectInfo<std::net::SocketAddr>>>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Response {
    if source.is_some_and(|Extension(source)| gateway.plugins.source(source.0.ip()).is_some()) {
        return super::super::bot_web::failure(
            wonton_protocol::BotWebFailure::PermissionDenied,
            &api::languages(&headers),
        );
    }
    let next = safe_next(&gateway, form.next.as_deref());
    if !gateway.check_owner_token(&form.token) {
        tracing::warn!("主人令牌不正确");
        return pages::login(&next, true, &api::languages(&headers));
    }
    // 主人令牌登录的核心会话是主人（ADR-0045）。
    let person = super::super::Person::owner(gateway.owner.username());
    let sid = gateway.sessions.create_core(&person);
    let cookie = set_cookie(CORE_COOKIE, &sid, CORE_TTL, gateway.secure_cookies());
    with_cookie(Redirect::to(&next).into_response(), cookie)
}

pub(super) async fn logout(State(gateway): State<Arc<Gateway>>, headers: HeaderMap) -> Response {
    for sid in cookies(&headers, CORE_COOKIE) {
        gateway.sessions.revoke_core(sid);
    }
    let expired = format!("{CORE_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0");
    with_cookie(Redirect::to("/").into_response(), expired)
}

/// 登录后的跳转只能留在核心自己的页面上（站内相对路径或核心域名下的绝对地址）。
fn safe_next(gateway: &Gateway, next: Option<&str>) -> String {
    next.and_then(|next| same_origin_path(&gateway.core_origin(), next))
        .unwrap_or_else(|| "/".to_owned())
}
