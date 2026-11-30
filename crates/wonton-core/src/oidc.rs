//! 小程序单点登录的身份提供方：Ory Hydra（选型见 ADR-0009“验证结果”）。
//!
//! Hydra 只负责 OAuth 2.0 / OIDC 协议本身；“用户是谁”由核心决定。浏览器到 Hydra 授权时，
//! Hydra 把它重定向到核心的登录和授权确认端点，核心根据自己的会话经管理接口接受请求。
//! 插件安装时核心在这里登记 OIDC 客户端，卸载时删除。

mod claims;
mod discovery;
mod hydra;
#[cfg(test)]
mod tests;

pub use claims::{CLIENT_SCOPES, granted_scopes, id_token_claims};
pub use discovery::{DISCOVERY_PATH, rewrite_discovery};
pub use hydra::Hydra;

use serde::Deserialize;

use crate::http::HttpError;

#[derive(Debug, thiserror::Error)]
pub enum OidcError {
    #[error("身份提供方不可达：{0}")]
    Unavailable(#[from] HttpError),
    #[error("身份提供方拒绝了请求（{context}，HTTP {status}）：{body}")]
    Rejected {
        context: String,
        status: u16,
        body: String,
    },
    #[error("身份提供方的响应不符合预期（{0}）")]
    Protocol(String),
}

/// 改写后的发现文档里注入插件用的端点：签发方和后台端点在插件网络里，授权和登出端点是浏览器地址。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Discovery {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub userinfo_endpoint: String,
}

#[derive(Debug, Clone)]
pub struct ClientSpec {
    pub id: String,
    pub secret: String,
    pub name: String,
    pub redirect_uris: Vec<String>,
    pub post_logout_redirect_uris: Vec<String>,
    pub token_endpoint_auth_method: &'static str,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClientRef {
    pub client_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    pub skip: bool,
    #[serde(default)]
    pub subject: String,
    pub client: ClientRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConsentRequest {
    #[serde(default)]
    pub subject: String,
    pub client: ClientRef,
    #[serde(default)]
    pub requested_scope: Vec<String>,
}
