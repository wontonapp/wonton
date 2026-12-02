use std::sync::Arc;

use axum::extract::Request;
use axum::response::{IntoResponse, Response};
use hyper::{StatusCode, header};

use super::super::Gateway;
use super::Submission;
use super::approve::approve;
use super::check::{check, refused};
use super::draft::draft;
use super::entry::PATH;
use super::respond::reply;
use super::store::{Outcome, Reserve};
use crate::l10n;
use crate::mcp::Refusal;
use crate::plugin::languages::Languages;

pub(super) async fn submit(gateway: Arc<Gateway>, req: Request, langs: Languages) -> Response {
    let bytes = match axum::body::to_bytes(req.into_body(), 64 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => return invalid(&langs),
    };
    let Ok(Submission { user_id, to }) = serde_urlencoded::from_bytes::<Submission>(&bytes) else {
        return invalid(&langs);
    };
    let (requester, target) = match check(&gateway, user_id.trim(), to.trim()) {
        Ok(pair) => pair,
        Err(reason) => return refused(reason, &langs),
    };
    let Some(bus) = gateway.mcp.as_ref().map(|endpoint| endpoint.bus.clone()) else {
        return reply(
            StatusCode::SERVICE_UNAVAILABLE,
            "confirmation_unavailable",
            l10n::text(&langs, "gateway-friend-request-unavailable", &[]),
            &langs,
        );
    };
    let id = match gateway.friend_requests.reserve(&target, requester.as_str()) {
        Ok(id) => id,
        Err(err) => {
            let (status, kind, text) = match err {
                Reserve::Duplicate => (
                    StatusCode::CONFLICT,
                    "duplicate",
                    l10n::text(&langs, "gateway-friend-request-duplicate", &[]),
                ),
                Reserve::TooMany => (
                    StatusCode::TOO_MANY_REQUESTS,
                    "too_many",
                    l10n::text(&langs, "gateway-friend-request-too-many", &[]),
                ),
            };
            return reply(status, kind, text, &langs);
        }
    };
    // 卡片收件人是管理员：按主人的语言（ADR-0043，同出站卡片）；页面本身仍跟游客的 Accept-Language。
    let draft = draft(&gateway, &gateway.plugins.owner_languages(), &target);
    let location = format!("{PATH}/{id}");
    let asking = async move {
        let outcome = match bus
            .ask_plugin_admin(requester.as_str().to_owned(), draft)
            .await
        {
            Ok(_ticket) => approve(&gateway, &target, &requester).await,
            Err(Refusal::Rejected) => Outcome::Denied,
            Err(Refusal::Expired) => Outcome::Expired,
            Err(Refusal::TooMany) => Outcome::Busy,
            Err(Refusal::Unavailable(message)) => Outcome::Unavailable(message),
            Err(other) => Outcome::Unavailable(other.message()),
        };
        gateway.friend_requests.finish(&id, outcome);
    };
    tokio::spawn(asking);
    let mut response = StatusCode::SEE_OTHER.into_response();
    response.headers_mut().insert(
        header::LOCATION,
        header::HeaderValue::from_str(&location).expect("路径合法"),
    );
    response
}

pub(super) fn invalid(langs: &Languages) -> Response {
    reply(
        StatusCode::BAD_REQUEST,
        "invalid_input",
        l10n::text(langs, "gateway-friend-request-invalid", &[]),
        langs,
    )
}
