use axum::response::Response;
use hyper::StatusCode;
use wonton_protocol::Gate;

use super::super::Gateway;
use super::super::Person;
use super::form::local_member;
use super::respond::reply;
use super::submit::invalid;
use crate::l10n;
use crate::matrix::invite_filter::ExactUserId;
use crate::plugin::languages::Languages;

/// 两个 ID 都过关才返回（发起人，对方成员用户名）；拒绝的原因小，响应到调用处再拼。发起人要是一个具体的
/// Matrix 用户（[`ExactUserId`]）：批准会把它原样写进名单。
pub(super) fn check(
    gateway: &Gateway,
    requester: &str,
    to: &str,
) -> Result<(ExactUserId, String), Refused> {
    let Some(target) = local_member(gateway, to).map(str::to_owned) else {
        return Err(Refused::Unknown);
    };
    let Some(requester) = ExactUserId::parse(requester) else {
        return Err(Refused::Invalid);
    };
    let server = gateway
        .matrix
        .as_ref()
        .map(|matrix| matrix.server_name())
        .unwrap_or_default();
    if requester.server_name().eq_ignore_ascii_case(server) {
        return Err(Refused::Local);
    }
    if target == gateway.owner.username() {
        return Err(Refused::Open);
    }
    match gateway.permissions(&Person::member(&target)).add_friends {
        Gate::Allow => Err(Refused::Open),
        // “朋友”模板（以及不认识、按 Deny 处理的取值）不能自己加好友，邀请会被拦在这里，页面也帮不上。
        Gate::Deny | Gate::Other => Err(Refused::Forbidden),
        Gate::AskAdmin => Ok((requester, target)),
    }
}

/// `check` 的拒绝原因。
pub(super) enum Refused {
    Unknown,
    Invalid,
    Local,
    Open,
    Forbidden,
}

pub(super) fn refused(refused: Refused, langs: &Languages) -> Response {
    match refused {
        Refused::Unknown => reply(
            StatusCode::NOT_FOUND,
            "invalid_input",
            l10n::text(langs, "gateway-friend-request-unknown", &[]),
            langs,
        ),
        Refused::Invalid => invalid(langs),
        Refused::Local => reply(
            StatusCode::CONFLICT,
            "not_needed",
            l10n::text(langs, "gateway-friend-request-local", &[]),
            langs,
        ),
        Refused::Open => reply(
            StatusCode::CONFLICT,
            "not_needed",
            l10n::text(langs, "gateway-friend-request-open", &[]),
            langs,
        ),
        Refused::Forbidden => reply(
            StatusCode::CONFLICT,
            "forbidden",
            l10n::text(langs, "gateway-friend-request-forbidden", &[]),
            langs,
        ),
    }
}
