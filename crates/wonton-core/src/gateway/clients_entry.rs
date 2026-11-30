//! 8484 上插件主机名的转发（ADR-0021「核心给入口容器开一个专用监听端口」、ADR-0090）：开关、入口头、
//! 公网路径规则、`setup_done`、头和 Cookie 的清理都在这里。对端是不是入口容器由 `entry_runtime` 的
//! `trusted_entry` 中间件把关；`/_wonton/` 前缀在插件主机名上归核心（ADR-0080）：访客链接的
//! `/_wonton/guest/<令牌>` 在 [`super::guest_entry`]，其余一律 404。
//!
//! `auth.credentials` 的入口：先要求已经成功发过密码（否则 409），再用应用的 `verify` 判 HTTP
//! `Basic`；没有 `verify` 时值匹配即放行。`.clients` 的网关验证在 C7，这里只管凭据。

mod auth;
mod dispatch;
mod errors;
mod forward;
mod host;

pub(super) use dispatch::dispatch;
pub(super) use errors::unavailable;
pub(super) use host::split_host;
