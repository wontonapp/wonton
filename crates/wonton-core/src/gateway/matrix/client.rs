//! `matrix.<base>`：已配对设备的 Matrix 客户端请求。

use std::sync::Arc;

use super::super::{Gateway, room_rules, send_limits};
use super::errors::matrix_error;
use super::forward::forward_client_api;
use axum::extract::Request;
use axum::response::Response;
use hyper::StatusCode;

/// `matrix.<base>`：只有已配对设备、只有客户端接口。错误按 Matrix 的格式给出，客户端的 SDK 能照常处理；
/// 不在这里用 `401`，免得 SDK 当成自己的访问令牌失效。
pub async fn client_request(gateway: Arc<Gateway>, req: Request) -> Response {
    if gateway
        .device_user(req.extensions().get().copied())
        .is_none()
    {
        return matrix_error(
            StatusCode::FORBIDDEN,
            "M_FORBIDDEN",
            "unauthenticated",
            "Matrix 只对经隧道接入的已配对设备开放",
        );
    }
    if super::super::matrix_rtc::is_prefixed(req.uri().path()) {
        return super::super::matrix_rtc::request(&gateway, req).await;
    }
    // 出站的邀请先过“加好友”这一项（ADR-0088）：AskAdmin 在这里挂住，等卡片答完再继续；
    // 后台任务要持有网关，所以进来的是 Arc。
    match super::super::friend_gate::check(&gateway, req).await {
        super::super::friend_gate::Outcome::Pass(req) => {
            // 受限成员的设备不许改邀请过滤的账号数据，核心写的名单才守得住（ADR-0088 第 9 节）。
            let req = match super::super::invite_filter_guard::check(&gateway, req) {
                Ok(req) => req,
                Err(refused) => return *refused,
            };
            deliver_client_request(&gateway, req).await
        }
        super::super::friend_gate::Outcome::Stop(response) => response,
        super::super::friend_gate::Outcome::Hold(waited) => waited.await.unwrap_or_else(|_| {
            matrix_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "M_UNKNOWN",
                "confirmation_unavailable",
                "等管理员回答的连接断了",
            )
        }),
    }
}

/// 门槛之后的共同下游：房间规则、说话计数、每人的邀请和消息频率，然后转发给 Tuwunel。
pub(crate) async fn deliver_client_request(gateway: &Gateway, req: Request) -> Response {
    let req = match room_rules::check(req).await {
        Ok(req) => req,
        Err(refused) => return *refused,
    };
    // 人在这个房间说了话：跳数清零（ADR-0045）。
    if let Some(room) = send_limits::counted_room(req.method(), req.uri().path()) {
        gateway.send_limits.device_sent(&room);
    }
    // 每人每分钟的发邀请、发消息上限（ADR-0051）：按设备认人，超了 SDK 按 retry_after_ms 自己等。
    if let Some(person) = gateway.device_user(req.extensions().get().copied()) {
        let req = match gateway.people_limits.check(req, &person).await {
            Ok(req) => req,
            Err(refused) => return *refused,
        };
        return forward_client_api(gateway, req).await;
    }
    forward_client_api(gateway, req).await
}
