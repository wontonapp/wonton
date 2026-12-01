//! Agent 调用链账本（ADR-0061 第 10 节，第 2 块）：一句话引出的所有 Agent 会话是一条链，
//! 链上记身份、层数和轮数，随时能停整条链。纯逻辑，不接 HTTP、Bot 插件和 MCP 工具
//! （第 3、6、7 块经这里的公开方法接）；发起人权限、房间表判断（#248）也归它们。
//! 线上类别（[`wonton_protocol::ChainError`] 等）用 wonton-protocol 已有的；账本自己的类型
//! （会话信息、停链结果、上限事件）只在核心内部第 2/3/6/8 块之间用，不上线。

mod budget;
mod cards;
mod layers;
mod ledger;
mod lookup;
pub mod settings;
mod state;
mod stop;
mod store;
#[cfg(test)]
mod tests;
mod turns;
mod types;
mod view;
mod wake;

pub use ledger::Chains;
pub(crate) use state::{ChainCard, LedgerState, SessionEntry};
pub use types::{ChainLedgerError, ChainLimitEvent, ChainSessionInfo, ChainStopOutcome, LiveTurn};
