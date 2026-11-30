//! `matrix.wonton.internal`：插件网络里声明的 `matrix.bot` 的 Bot 请求。

use axum::extract::Request;
use axum::response::Response;
use hyper::{Method, StatusCode};

use super::super::send_limits::hop_card;
use super::super::{Gateway, Identity, chain_mentions, client_addr, pushers, room_rules};
use super::errors::matrix_error;
use super::forward::forward_client_api;
use crate::plugin::Permission;

/// `matrix.wonton.internal`：插件网络里的 Bot（`WONTON_MATRIX_HOMESERVER`）。只转发声明了 `matrix.bot` 的
/// 插件的请求，按来源地址认出插件（见 [`crate::plugin::sources`]），再凭访问令牌认出是哪个 Bot（`whoami`，
/// 按令牌的哈希缓存）：只放行这个插件自己的 Bot，插件拿别人的令牌来转发得到 403（ADR-0045）。其余规则同
/// `matrix.<base>`。
pub async fn bot_request(gateway: &Gateway, req: Request) -> Response {
    let source = client_addr(&req).and_then(|addr| gateway.plugins.source(addr.ip()));
    let source = match source {
        Some(source) if source.permissions.contains(&Permission::MatrixBot) => source,
        Some(source) => {
            return matrix_error(
                StatusCode::FORBIDDEN,
                "M_FORBIDDEN",
                "permission_denied",
                &format!("插件 {} 没有申请 matrix.bot 权限", source.id),
            );
        }
        None => {
            // 恢复时来源还没登记（每个插件是轮到它恢复才登记），排在后面的 Bot 的请求会先落在这里：
            // 这时候一样是可重试的，答 403 上游就停了同步。
            if gateway.plugins.restoring() {
                return super::super::api::retry_later(matrix_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "M_UNKNOWN",
                    "restoring",
                    "核心正在恢复插件，稍后重试",
                ));
            }
            return matrix_error(
                StatusCode::FORBIDDEN,
                "M_FORBIDDEN",
                "unauthenticated",
                "这个地址只给插件网络里的 Bot 用",
            );
        }
    };
    // matrix-sdk 建客户端时先取 `/_matrix/client/versions`，那时还没有恢复会话、没有令牌；Matrix 服务器本来也
    // 公开这个接口。其余路径都要求令牌。
    if req.method() == Method::GET && req.uri().path() == "/_matrix/client/versions" {
        return forward_client_api(gateway, req).await;
    }
    // 核心刚起来、插件还在恢复：来源要等恢复才登记，Tuwunel 也可能还没就绪。这时的令牌本身没错，
    // 答 503 让适配器重试（`bot_user_of_token` 只会给 403，上游把她当永久错误停掉同步）。
    if gateway.plugins.restoring() {
        return super::super::api::retry_later(matrix_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "M_UNKNOWN",
            "restoring",
            "核心正在恢复插件，稍后重试",
        ));
    }
    if let Err(refused) = check_bot_token(gateway, &source, req.headers()).await {
        return *refused;
    }
    // Bot 只能注册指向推送代理的 pusher，见 `pushers`。
    let req = if pushers::is_pushers_set(req.method(), req.uri().path()) {
        match pushers::check(req).await {
            Ok(req) => req,
            Err(refused) => return *refused,
        }
    } else {
        req
    };
    let req = match room_rules::check(req).await {
        Ok(req) => req,
        Err(refused) => return *refused,
    };
    let (req, sent) = match gateway
        .send_limits
        .check_bot_send(req, gateway.matrix.as_deref())
        .await
    {
        Ok((req, sent)) => (req, sent),
        Err(refused) => {
            if let Some(stopped) = refused.stopped {
                hop_card::ask_to_continue(gateway, stopped);
            }
            return refused.response;
        }
    };
    // 数跳数的同一处挂叫回标签（第 8 块）：转发前认链，应答的事件 ID 记到账本。
    let pending = sent
        .as_ref()
        .and_then(|sent| chain_mentions::prepare(gateway, sent));
    let is_sync = is_sync_request(req.method(), req.uri().path());
    let response = forward_client_api(gateway, req).await;
    // 同步是 Bot 还能收到消息的唯一证据：记下来，插件健康时才不会被上游写死的 connected 骗过去
    // （见 [`crate::plugin::PluginManager::stalled_bot_sync`]）。
    if is_sync && response.status().is_success() {
        gateway.plugins.note_bot_sync(&source.id);
    }
    match pending {
        Some(pending) => chain_mentions::after_send(gateway, pending, response).await,
        None => response,
    }
}

/// 令牌是谁，必须且只是这个插件记录在案的 Bot。真认不出（whoami 401/403）与问不到（Tuwunel 没连上、5xx）
/// 分开答：只有前者是永久错误。
async fn check_bot_token(
    gateway: &Gateway,
    source: &crate::plugin::sources::Source,
    headers: &hyper::HeaderMap,
) -> Result<(), Box<Response>> {
    let token = headers
        .get(hyper::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let Some(token) = token else {
        return Err(Box::new(matrix_error(
            StatusCode::FORBIDDEN,
            "M_FORBIDDEN",
            "unauthenticated",
            "Bot 的请求要带它的 Matrix 访问令牌",
        )));
    };
    match gateway.bot_identity(token).await {
        Identity::Bot(user) if gateway.plugins.is_bot_user(&source.id, &user) => Ok(()),
        Identity::Bot(user) => {
            tracing::warn!(plugin = %source.id, bot = %user, "插件拿别的 Bot 的令牌转发请求");
            Err(Box::new(matrix_error(
                StatusCode::FORBIDDEN,
                "M_FORBIDDEN",
                "unauthenticated",
                "这个令牌不是这个插件自己的 Bot 的",
            )))
        }
        Identity::Unknown => Err(Box::new(matrix_error(
            StatusCode::FORBIDDEN,
            "M_FORBIDDEN",
            "unauthenticated",
            "认不出这个访问令牌是谁",
        ))),
        // 问不到不等于令牌失效：Tuwunel 一起在重启、网络没通都会到这里。
        Identity::Unavailable => Err(Box::new(super::super::api::retry_later(matrix_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "M_UNKNOWN",
            "unavailable",
            "问不到 Tuwunel 这个令牌是谁，稍后重试",
        )))),
    }
}

/// 长轮询同步：上游的 `sync` 循环（`/_matrix/client/v3/sync?since=…&timeout=30000`）。
fn is_sync_request(method: &Method, path: &str) -> bool {
    *method == Method::GET && path.ends_with("/sync")
}
