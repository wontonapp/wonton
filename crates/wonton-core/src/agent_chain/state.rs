//! 账本的内存状态：会话、卡片、链、活动和这次提交攒下的事件。

use std::collections::{BTreeMap, HashMap};

use wonton_protocol::{BotRef, ChainLimits};

use super::store;
use super::types::ChainLimitEvent;

#[derive(Clone)]
pub(crate) struct SessionEntry {
    pub(super) chain: String,
    pub(super) bot: BotRef,
    pub(super) layer: u32,
    /// 这一轮说话的人。
    pub(super) sender: Option<String>,
    pub(super) live: bool,
}

#[derive(Clone)]
pub(crate) struct ChainCard {
    pub(super) chain: String,
    pub(super) answered: bool,
}

#[derive(Clone)]
pub(crate) struct LedgerState {
    /// 新开的链抄一份开链当时的全局上限；设置后来改了只影响新链（旧链用"再给一份"）。
    pub(super) default_limits: ChainLimits,
    pub(super) chains: BTreeMap<String, store::StoredChain>,
    pub(super) sessions: HashMap<String, SessionEntry>,
    /// 消息事件 ID → 链 ID，见 `wake`。内存态，不落盘。
    pub(super) wake: HashMap<String, String>,
    /// 卡片 ID → 所属链。内存态：重启后链都转 `Ended`，停链撤卡不再发生。
    pub(super) cards: HashMap<String, ChainCard>,
    /// 每条链最近一次活动的序号（视图排序用），加全局计数器。内存态。
    pub(super) activity: HashMap<String, u64>,
    pub(super) tick: u64,
    /// 这次操作里攒下的"用到上限"事件，提交后统一定时发出（见 `mutate`）。
    pub(super) events: Vec<ChainLimitEvent>,
    /// 这次操作动了要落盘的数据；内存态操作不置位、不写盘。
    pub(super) dirty: bool,
}

impl LedgerState {
    pub(super) fn empty() -> Self {
        Self {
            default_limits: ChainLimits::default(),
            chains: BTreeMap::new(),
            sessions: HashMap::new(),
            wake: HashMap::new(),
            cards: HashMap::new(),
            activity: HashMap::new(),
            tick: 0,
            events: Vec::new(),
            dirty: false,
        }
    }
}
