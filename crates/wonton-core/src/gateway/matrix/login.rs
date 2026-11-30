//! `POST /_wonton/matrix/login-token`：给已配对设备签 Tuwunel 的登录令牌。

use std::sync::Arc;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use hyper::StatusCode;
use serde::{Deserialize, Serialize};

use super::super::api::error_response;
use super::super::{Gateway, TunnelPeer};
use super::errors::{KIND_UNAVAILABLE, UNAVAILABLE};
use crate::matrix::{JWT_LOGIN_TYPE, LOGIN_TOKEN_TTL_SECS};

/// 登录令牌接口的响应。客户端在 `expires_in` 秒内用它调一次 `POST {homeserver_url}/_matrix/client/v3/login`
/// （`{"type": login_type, "token": token}`）；设备自己登录，设备 ID 和刷新令牌都归设备。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginToken {
    /// Matrix 客户端接口的地址：`<scheme>://matrix.<base>[:端口]`，经隧道访问，`Host` 原样保留。
    pub homeserver_url: String,
    /// Tuwunel 的 `server_name`，即 Matrix 用户 ID 冒号后的部分。
    pub server_name: String,
    /// 设备所属用户的 Matrix 用户 ID，如 `@owner:wonton.localhost`。主人的设备是主人，家人的设备是这个家人（ADR-0045）。
    pub user_id: String,
    /// 登录请求的 `type`：`org.matrix.login.jwt`。
    pub login_type: String,
    /// 一次性的登录 JWT（Ed25519 签名，声明见 ADR-0009 的验证结果 M0-2）。
    pub token: String,
    /// 令牌还能用多少秒。
    pub expires_in: u64,
}

/// `POST /_wonton/matrix/login-token`。设备属于谁，令牌就是谁的账号（ADR-0045）：主人的设备签主人的，
/// 家人的设备签这个家人的；账号在第一次登录时由 JWT 建。
pub async fn login_token(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
) -> Response {
    let Some(person) = gateway.device_person(peer.map(|Extension(peer)| peer)) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            "只给经隧道接入的已配对设备签发 Matrix 登录令牌",
        );
    };
    let Some(matrix) = &gateway.matrix else {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            KIND_UNAVAILABLE,
            UNAVAILABLE,
        );
    };
    let add_friends = gateway.permissions(&person).add_friends;
    let localpart = person.username;
    // 账号第一次登录时 Tuwunel 才建号，过滤也只能这时候写；写不进去就不发令牌，别让人带着没过滤的账号上线。
    // 内容按“加好友”这一项：要管理员批或不能的，家外的邀请在这里就挡住（ADR-0088 第 9 节）。
    if let Err(error) = matrix.ensure_invite_filter(&localpart, add_friends).await {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            KIND_UNAVAILABLE,
            &format!("写邀请过滤失败：{error}"),
        );
    }
    Json(LoginToken {
        homeserver_url: gateway.public.origin(&gateway.public.matrix_host()),
        server_name: matrix.server_name().to_owned(),
        user_id: matrix.user_id(&localpart),
        login_type: JWT_LOGIN_TYPE.to_owned(),
        token: matrix.login_token(&localpart),
        expires_in: LOGIN_TOKEN_TTL_SECS,
    })
    .into_response()
}
