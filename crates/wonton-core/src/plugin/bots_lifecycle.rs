//! 建和删一个 Bot（ADR-0045）：每个 Bot 一组容器（`bots.services` 里的服务），自己的 Matrix 身份、模型
//! 凭据和总线令牌。只动这个 Bot 的容器，别的 Bot 不重启。给后续任务用的入口：家人加入时建私人 Bot、
//! 移除家人时删他的 Bot、Bot 的名单变了重建它的服务。
//!
//! 各职责分在同名子模块。

mod create;
mod deploy;
mod fill;
mod readback;
mod rebuild;
mod remove;

/// 建好的 Bot。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BotCreated {
    pub bot: String,
    pub user_id: String,
    pub home_room: String,
}
