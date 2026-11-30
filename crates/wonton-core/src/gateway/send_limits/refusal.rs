use std::collections::BTreeSet;

use axum::response::{IntoResponse, Response};
use hyper::StatusCode;
use hyper::header::{HeaderName, HeaderValue};
use serde_json::json;
use wonton_protocol::{GATEWAY_REFUSAL_HEADER, GatewayRefusal};

use super::super::pages;
use super::HOP_LIMIT_ERRCODE;

/// 跳数到顶：某个房间里几个 Bot 来回说得太多，被网关停下。一个回合只出一次，拿它发“继续”卡片。
#[derive(Clone, Debug)]
pub(crate) struct HopLimitReached {
    pub room_id: String,
    /// 这个回合里在说话的 Bot（含被停下的那个），排序去重；认不出用户 ID 的按令牌哈希记，不在这里。
    pub bot_user_ids: Vec<String>,
}

/// Bot 的发送被挡住：给 Bot 的响应，跳数到顶的那一次带上事件。
pub(crate) struct Refused {
    pub response: Response,
    pub stopped: Option<HopLimitReached>,
}

impl Refused {
    pub(super) fn plain(response: Response) -> Self {
        Self {
            response,
            stopped: None,
        }
    }
}

/// 事件里的 Bot 名单：本回合在说话的，加上被停下的这个，排序去重。
pub(super) fn with_the_stopped_bot(bot_user_ids: Vec<String>, user: Option<String>) -> Vec<String> {
    let mut ids: BTreeSet<String> = bot_user_ids.into_iter().collect();
    if let Some(user) = user {
        ids.insert(user);
    }
    ids.into_iter().collect()
}

/// 跳数到顶的拒绝：403，`errcode` 是 [`HOP_LIMIT_ERRCODE`]，SDK 不重试，又能从错误里认出类别（matrix-sdk 读
/// 不到响应头，`M_FORBIDDEN` 的其余字段它也丢掉）；响应头照样带 [`GATEWAY_REFUSAL_HEADER`]。
pub(super) fn hop_limited() -> Response {
    let mut response = (
        StatusCode::FORBIDDEN,
        axum::Json(json!({
            "errcode": HOP_LIMIT_ERRCODE,
            "error": "人上一次在这个房间说话之后，几个 Bot 来回说得太多了，等人说一句或主人选“继续”",
        })),
    )
        .into_response();
    response.headers_mut().insert(
        HeaderName::from_static(GATEWAY_REFUSAL_HEADER),
        HeaderValue::from_static(GatewayRefusal::HopLimit.as_str()),
    );
    response
}

pub(super) fn rate_limited(retry_after_ms: u64) -> Response {
    let mut response = (
        StatusCode::TOO_MANY_REQUESTS,
        axum::Json(json!({
            "errcode": "M_LIMIT_EXCEEDED",
            "error": "这个房间里消息发得太密，稍等再发",
            "retry_after_ms": retry_after_ms,
        })),
    )
        .into_response();
    response.headers_mut().insert(
        pages::ERROR_HEADER,
        HeaderValue::from_static("rate_limited"),
    );
    response
}
