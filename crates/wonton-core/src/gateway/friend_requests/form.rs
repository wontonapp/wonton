use axum::response::Response;
use hyper::StatusCode;

use super::super::Gateway;
use super::super::pages::escape;
use super::entry::PATH;
use super::respond::page;
use crate::l10n;
use crate::plugin::languages::Languages;

pub(super) fn form(gateway: &Gateway, langs: &Languages, to: &str) -> Response {
    let to = to.trim();
    let target = local_member(gateway, to);
    let intro = l10n::text(langs, "gateway-friend-request-intro", &[]);
    let target_field = match &target {
        Some(member) => format!(
            "<p>{}</p><input type=\"hidden\" name=\"to\" value=\"{}\">",
            escape(&l10n::text(
                langs,
                "gateway-friend-request-target",
                &[("target", display_name(gateway, member).as_str().into())],
            )),
            escape(to),
        ),
        None => format!(
            "<p><label>{}</label><input name=\"to\" value=\"{}\" placeholder=\"@bob:example.org\" required></p>",
            escape(&l10n::text(langs, "gateway-friend-request-to", &[])),
            escape(to),
        ),
    };
    let body = format!(
        "<h1>{}</h1><p>{}</p><form method=\"post\" action=\"{PATH}\">\
         <p><label>{label}</label><input name=\"user_id\" autocomplete=\"username\" placeholder=\"@you:example.org\" required autofocus></p>\
         {target_field}\
         <p><button type=\"submit\">{submit}</button></p></form>",
        escape(&l10n::text(langs, "gateway-friend-request-title", &[])),
        escape(&intro),
        label = escape(&l10n::text(langs, "gateway-friend-request-you", &[])),
        submit = escape(&l10n::text(langs, "gateway-friend-request-submit", &[])),
    );
    page(StatusCode::OK, body, langs, false)
}

/// 一次要有几个人的名字：对方成员的显示名，用来写提示和卡片。
pub(super) fn display_name(gateway: &Gateway, target: &str) -> String {
    gateway
        .members
        .get(target)
        .map(|member| member.display_name)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| format!("@{target}"))
}

/// 对方是不是这台服务器上还留着的成员；返回用户名。
pub(super) fn local_member<'a>(gateway: &Gateway, user_id: &'a str) -> Option<&'a str> {
    let server = gateway.matrix.as_ref().map(|matrix| matrix.server_name())?;
    let (localpart, host) = user_id.trim().split_once(':')?;
    if !localpart.starts_with('@') || !host.eq_ignore_ascii_case(server) {
        return None;
    }
    let localpart = &localpart[1..];
    if localpart == gateway.owner.username() {
        return Some(localpart);
    }
    gateway
        .members
        .get(localpart)
        .filter(|member| member.status != wonton_protocol::MemberStatus::Removed)
        .map(|_| localpart)
}
