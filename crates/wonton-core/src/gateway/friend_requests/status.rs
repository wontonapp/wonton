use axum::response::Response;
use hyper::StatusCode;

use super::super::Gateway;
use super::super::pages::escape;
use super::form::display_name;
use super::respond::{page, reply};
use super::store::Outcome;
use crate::l10n;
use crate::plugin::languages::Languages;

pub(super) fn status(gateway: &Gateway, langs: &Languages, id: &str) -> Response {
    let Some(entry) = gateway.friend_requests.get(id) else {
        return reply(
            StatusCode::NOT_FOUND,
            "not_found",
            l10n::text(langs, "gateway-friend-request-unknown", &[]),
            langs,
        );
    };
    let waiting = format!(
        "<p>{}</p><p class=\"muted\">{}</p>",
        escape(&l10n::text(
            langs,
            "gateway-friend-request-waiting",
            &[(
                "target",
                display_name(gateway, &entry.target).as_str().into()
            )],
        )),
        escape(&entry.requester),
    );
    match &entry.outcome {
        None => page(StatusCode::OK, waiting, langs, true),
        Some(outcome) => {
            let (status, kind, text) = match outcome {
                Outcome::Approved => (
                    StatusCode::OK,
                    "approved",
                    l10n::text(langs, "gateway-friend-request-approved", &[]),
                ),
                Outcome::Open => (
                    StatusCode::OK,
                    "open",
                    l10n::text(langs, "gateway-friend-request-open", &[]),
                ),
                Outcome::Denied => (
                    StatusCode::FORBIDDEN,
                    "denied",
                    l10n::text(langs, "gateway-friend-request-denied", &[]),
                ),
                Outcome::Expired => (
                    StatusCode::REQUEST_TIMEOUT,
                    "expired",
                    l10n::text(langs, "gateway-friend-request-expired", &[]),
                ),
                Outcome::Changed => (
                    StatusCode::FORBIDDEN,
                    "permission_denied",
                    l10n::text(langs, "gateway-friend-request-changed", &[]),
                ),
                Outcome::Busy => (
                    StatusCode::TOO_MANY_REQUESTS,
                    "too_many",
                    l10n::text(langs, "gateway-friend-request-too-many", &[]),
                ),
                Outcome::Unavailable(message) => (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "confirmation_unavailable",
                    format!(
                        "{}（{message}）",
                        l10n::text(langs, "gateway-friend-request-unavailable", &[])
                    ),
                ),
            };
            reply(status, kind, text, langs)
        }
    }
}
