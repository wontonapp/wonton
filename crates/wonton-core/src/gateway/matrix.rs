//! App 登录和使用 Matrix（ADR-0009 的“接口：App 登录和使用 Matrix”）。只给经隧道接入的已配对设备：
//!
//! | 方法 | 地址 | 说明 |
//! | --- | --- | --- |
//! | POST | `<base>/_wonton/matrix/login-token` | 签一个 Tuwunel 登录用的一次性 JWT，连同 homeserver 地址；发令牌前按“加好友”权限项写好账号的邀请过滤（[`crate::matrix::invite_filter`]） |
//! | 任意 | `matrix.<base>/_matrix/client/…`、`/_matrix/media/…` | Matrix 客户端接口，转发给 Tuwunel |
//! | 任意 | `matrix.<base>/_wonton/matrix-rtc/…` | MatrixRTC 授权服务，转给 `matrix_rtc` 的提供方（[`super::matrix_rtc`]） |
//! | 任意 | `matrix.<base>/_matrix/client/…`（Bot 令牌） | 插件 Bot 的 Matrix 请求，按 Bot 身份转发：核心还在恢复插件、或问不到 Tuwunel 时回带 `Retry-After` 的可重试 503，确实认不出令牌才回 403 |
//!
//! 登录令牌能换出主人的 Matrix 账号，所以接口只认隧道身份（局域网浏览器的核心会话不行），用 `POST` 让核心
//! 域名上的跨站修改拦截对它生效，也不发 CORS 头，插件网页读不到响应。核心没有接 Tuwunel 时两个入口都如实报
//! `matrix_unavailable`。
//!
//! 各入口按职责分在同名子模块。

mod bot;
mod client;
mod errors;
mod forward;
mod login;
mod paths;

#[cfg(test)]
mod tests;

pub use bot::bot_request;
pub use client::client_request;
pub use login::{LoginToken, login_token};

pub(super) use client::deliver_client_request;
pub(crate) use errors::matrix_error;
pub(super) use errors::refusal;
pub(super) use paths::{is_ambiguous, percent_decode};
