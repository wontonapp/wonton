//! Bot 发消息的频率和跳数（ADR-0045 的“频率和跳数”）。只数
//! `PUT /_matrix/client/{版本}/rooms/{房间}/send/{类型}/{txn}`，类型是 `m.room.message`、`m.room.encrypted`、
//! `m.sticker`；状态事件、回执、输入状态、to-device 都不算。设备和 Bot 两个入口分开：Bot 的发送按（Bot 的
//! 访问令牌哈希，房间）限频、按房间数跳数；设备（人）的发送只把所在房间的跳数清零。
//!
//! - **频率**：令牌桶，每个（令牌哈希，房间）每分钟最多 [`SendLimits::per_minute`] 条，桶容量
//!   [`SendLimits::burst`]。超了回 429 `M_LIMIT_EXCEEDED` 带 `retry_after_ms`，SDK 自己会等。编辑也算。
//! - **跳数**：数人上一次说话之后，不同 Bot 之间的来回：一条 Bot 消息的发送者和这个房间上一条 Bot 消息的发送者
//!   不同，才算一跳。同一个 Bot 连着发（进度、分段回复）不算；编辑（`m.relates_to.rel_type` 是 `m.replace`）
//!   既不算一跳，也不改“上一条是谁发的”。设备发一条清零；房间闲置 [`SendLimits::idle_reset`] 没有消息也清零，
//!   条目一并清掉，内存不无限涨；主人在“已停下”卡片上选“继续”也清零（[`SendLimiter::resume`]）。到了
//!   [`SendLimits::hop_limit`] 跳，再来一跳回 403，`errcode` 是 [`HOP_LIMIT_ERRCODE`]、`x-wonton-error: hop_limit`，
//!   SDK 不重试；还是上一条那个 Bot 接着说照样放行。
//! - **同一个 txn 重发**（SDK 重试）不重复计数：数过的 txn 记在桶里，重发直接放行，由上游按 txn 去重。
//! - 计数只在内存里，核心重启从头算（ADR-0045 允许近似）。
//!
//! 只为认编辑读一遍请求体：`m.relates_to` 在加密消息里也是明文（Matrix 规范要求，matrix-sdk 照做），读到的原始
//! 字节原样装回。Bot 的用户 ID 用 `whoami` 取，按令牌哈希缓存；取不到不挡消息，按令牌哈希认 Bot。

mod clock;
mod counted;
mod edit;
pub(super) mod hop_card;
#[cfg(test)]
mod hop_limit_tests;
mod identity;
mod limiter;
mod limits;
mod refusal;
mod state;

pub(crate) use clock::{Clock, system_clock};
pub(super) use counted::counted_room;
pub(crate) use identity::{Identity, token_hash};
pub use limiter::SendLimiter;
pub(crate) use limiter::SentMessage;
pub use limits::SendLimits;
pub(crate) use refusal::HopLimitReached;
pub(crate) use wonton_protocol::HOP_LIMIT_ERRCODE;
