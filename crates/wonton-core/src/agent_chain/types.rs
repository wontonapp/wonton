//! 账本对外的结果、事件和错误类型。

use std::path::PathBuf;

use wonton_protocol::{BotRef, ChainError, ChainLimitKind};

/// 账本里一个会话的登记：会话 ID → 链、Bot、层。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainSessionInfo {
    pub session: String,
    pub chain: String,
    pub bot: BotRef,
    pub layer: u32,
    /// 这一轮说话的人。
    pub sender: Option<String>,
    /// 还活着：没报结束、没被停链取消。重启后一律为假。
    pub live: bool,
}

/// 这个 Bot 当前进行中的轮次（Go 联邦线 #353 用）：一条链上还活着的一轮和说话人。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveTurn {
    pub chain: String,
    pub session: String,
    pub sender: String,
}

/// 停链的交出项：要取消的活轮次，加上带这条链、还没答的卡片（要撤回）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChainStopOutcome {
    pub turns: Vec<ChainSessionInfo>,
    pub cards: Vec<String>,
}

/// 链到上限的那一下（轮数）。每次进入 `limit_reached` 恰好发出一次；
/// 层数不算——层数超了只拒那一跳，不翻链的状态，也没有"再给一份"。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainLimitEvent {
    pub chain: String,
    pub kind: ChainLimitKind,
}

/// 账本操作的错误。网关要回给 Bot 插件的拒绝包在 [`ChainLedgerError::Rejected`]（线上类别
/// 原样透传）；其余是账本自己的状态错误和落盘失败。
#[derive(Debug, thiserror::Error)]
pub enum ChainLedgerError {
    #[error("链拒绝：{0:?}")]
    Rejected(ChainError),
    #[error("链 {0} 不存在")]
    UnknownChain(String),
    #[error("卡片 {0} 没有登记在账本里")]
    UnknownCard(String),
    #[error("链 {chain} 不在 limit_reached，给不了新的一份")]
    NotAtLimit { chain: String },
    #[error("{0}")]
    Invalid(String),
    #[error("链账本损坏：{path}: {message}")]
    Corrupt { path: PathBuf, message: String },
    #[error("链账本读写失败：{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("链账本序列化失败：{0}")]
    Serialize(String),
}
