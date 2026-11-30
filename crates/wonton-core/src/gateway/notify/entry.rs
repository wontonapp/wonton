//! HTTP 入口：认出来源插件和权限、只收 POST 和 PUT，把通知发进私聊，发不进去时报错。

use axum::Json;
use axum::extract::Request;
use axum::response::{IntoResponse, Response};
use hyper::{Method, StatusCode};
use serde_json::json;
use wonton_protocol::{NOTICE_FIELD, NoticeLevel};

use super::body::{Read, read_request};
use super::compose::display_name;
use super::limit::drop_and_tell;
use crate::gateway::api::error_response;
use crate::gateway::{Gateway, client_addr};
use crate::plugin::Permission;

pub async fn request(gateway: &Gateway, req: Request) -> Response {
    let Some(notices) = &gateway.notices else {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "matrix_unavailable",
            "核心没有接聊天服务，收不了通知",
        );
    };
    let source = client_addr(&req).and_then(|addr| gateway.plugins.source(addr.ip()));
    let source = match source {
        Some(source) if source.permissions.contains(&Permission::Notify) => source,
        Some(source) => {
            return error_response(
                StatusCode::FORBIDDEN,
                "permission_denied",
                &format!("插件 {} 没有申请 notify 权限", source.id),
            );
        }
        None => {
            return error_response(
                StatusCode::FORBIDDEN,
                "unauthenticated",
                "这个地址只给插件网络里的插件用",
            );
        }
    };
    if let Some(reject) = method(&req) {
        return reject;
    }
    let mut notice = match read_request(gateway, &source.id, req).await {
        Read::Notice(notice) => notice,
        Read::Invalid(message) => {
            return error_response(StatusCode::BAD_REQUEST, "invalid_input", &message);
        }
    };
    notice.plugin_name = display_name(gateway, &source.id);

    if let Err(denied) = gateway.notify_limiter.admit(&source.id) {
        return drop_and_tell(gateway, notices, &notice, denied).await;
    }

    let mut body = format!("{}：{}", notice.plugin_name, notice.title);
    if let Some(text) = &notice.body {
        body.push('\n');
        body.push_str(text);
    }
    // info 按 Matrix 的推送规则不通知（.m.rule.suppress_notices），warning、critical 推送。
    let content = json!({
        "msgtype": match notice.level {
            NoticeLevel::Info => "m.notice",
            _ => "m.text",
        },
        "body": body,
        NOTICE_FIELD: notice,
    });
    match notices.send(&content).await {
        // 上游的通用 Webhook 只认 200（青龙把 201 记成失败）；正文给 `{}`，ntfy、Gotify 的客户端会解 JSON。
        Ok(_) => (StatusCode::OK, Json(json!({}))).into_response(),
        Err(e) => error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "matrix_unavailable",
            &format!("发不进聊天：{e}"),
        ),
    }
}

/// ntfy 默认用 `PUT` 发、Gotify 用 `POST`；路径当主题用，不看。
fn method(req: &Request) -> Option<Response> {
    if req.method() == Method::POST || req.method() == Method::PUT {
        return None;
    }
    Some(error_response(
        StatusCode::METHOD_NOT_ALLOWED,
        "invalid_input",
        "这个接口只收 POST 和 PUT",
    ))
}
