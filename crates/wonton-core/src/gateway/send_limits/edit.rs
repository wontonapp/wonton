use axum::body::{Body, to_bytes};
use axum::extract::Request;
use hyper::StatusCode;
use serde_json::Value;

use super::super::matrix::matrix_error;
use super::refusal::Refused;

/// 认编辑时读请求体的上限：Matrix 的事件最大 64 KiB，留一倍余量。
const MAX_BODY: usize = 128 * 1024;

/// 读出请求体看是不是编辑（`m.relates_to.rel_type` 是 `m.replace`）和话题根（`rel_type` 是
/// `m.thread` 时的 `event_id`；加密消息的 `m.relates_to` 在密文外，两种都读得到），再把原始
/// 字节装回去。读不出 JSON 的不算编辑、没有话题，交给上游判断。
pub(super) async fn read_edit(
    req: Request,
) -> Result<(Request, bool, Option<String>), Box<Refused>> {
    let (parts, body) = req.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return Err(Box::new(Refused::plain(matrix_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "M_TOO_LARGE",
            "invalid_input",
            "消息太大",
        ))));
    };
    let relates = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|content| content.pointer("/m.relates_to").cloned());
    let rel_type = relates
        .as_ref()
        .and_then(|relates| relates.get("rel_type"))
        .and_then(Value::as_str);
    let edit = rel_type == Some("m.replace");
    let thread = (rel_type == Some("m.thread"))
        .then(|| {
            relates
                .as_ref()
                .and_then(|relates| relates.get("event_id"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .flatten();
    Ok((Request::from_parts(parts, Body::from(bytes)), edit, thread))
}
