//! 账本的打开、提交（锁内落盘）和列表版本；事件在锁外发给回调。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use wonton_protocol::{AgentChainStatus, ChainLimits};

use super::state::LedgerState;
use super::store;
use super::types::{ChainLedgerError, ChainLimitEvent};

type LimitHandler = Arc<dyn Fn(&ChainLimitEvent) + Send + Sync>;

/// 调用链账本。所有方法线程安全；写操作串行（锁内落盘），事件在锁外逐条发给回调。
pub struct Chains {
    pub(super) state: Mutex<LedgerState>,
    pub(super) path: PathBuf,
    pub(super) on_limit: Mutex<Option<LimitHandler>>,
    /// 列表的版本：任何一次提交都加一，App 的链列表长轮询挂在它上面。
    pub(super) revision: watch::Sender<u64>,
}

impl Chains {
    /// 打开账本：读回数据目录下的账本文件（如 `core_state_dir().join("agent-chains.json")`）。
    /// 进行中的链按 ADR-0061 第 2 节转成 `Ended`（重启时所有连接都断），计数原样保留给 App；
    /// 停过的链维持 `Stopped`。文件缺失等于没有链，坏文件报错不顶替。
    pub fn open(
        path: impl Into<PathBuf>,
        default_limits: ChainLimits,
    ) -> Result<Self, ChainLedgerError> {
        let path = path.into();
        let mut chains = BTreeMap::new();
        for mut chain in store::read(&path)? {
            if matches!(
                chain.status,
                AgentChainStatus::Running | AgentChainStatus::LimitReached
            ) {
                // 重启时所有连接都断：进行中的链没有能取消的会话，记成做完。
                chain.status = AgentChainStatus::Ended;
                chain.limit_kind = None;
            }
            if chains.insert(chain.chain.clone(), chain).is_some() {
                return Err(ChainLedgerError::Corrupt {
                    path: path.clone(),
                    message: "重复的链 ID".into(),
                });
            }
        }
        Ok(Self {
            state: Mutex::new(LedgerState {
                default_limits,
                chains,
                ..LedgerState::empty()
            }),
            path,
            on_limit: Mutex::new(None),
            revision: watch::channel(0).0,
        })
    }

    /// 注册"用到上限"的回调（第 3 块拿它发上限卡片，在开始对外服务前设置一次）。
    /// 回调在账本锁外逐条调用；不要再调回账本，会死锁。
    pub fn on_limit_event(&self, handler: LimitHandler) {
        *self
            .on_limit
            .lock()
            .expect("agent chain ledger lock poisoned") = Some(handler);
    }

    /// 列表的当前版本（[`Self::view`] 的 `revision`）。
    pub fn revision(&self) -> u64 {
        *self.revision.borrow()
    }

    /// 版本变化的订阅：App 的列表长轮询挂在它上面。
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.revision.subscribe()
    }

    /// 改全局上限（设置“Agent”一页）：只影响之后新开的链，旧链用“再给一份”。
    pub fn set_default_limits(&self, limits: ChainLimits) {
        let mut state = self.state.lock().expect("agent chain ledger lock poisoned");
        state.default_limits = limits;
        self.bump_revision();
    }

    /// 落盘类操作：克隆状态 → 改 → 有落盘改动就原子写盘 → 写成功才提交到内存。
    /// 写失败时内存不动（拒绝和改动都没发生），错误原样返回。
    /// 攒下的上限事件在锁释放后逐条发给回调，回调里不能再进账本。
    pub(super) fn mutate<T>(
        &self,
        f: impl FnOnce(&mut LedgerState) -> Result<T, ChainLedgerError>,
    ) -> Result<T, ChainLedgerError> {
        let (result, events) = {
            let mut state = self.state.lock().expect("agent chain ledger lock poisoned");
            let mut next = state.clone();
            let result = f(&mut next);
            let events = std::mem::take(&mut next.events);
            if next.dirty {
                let chains: Vec<&store::StoredChain> = next.chains.values().collect();
                store::write(&self.path, &chains)?;
                *state = next;
                self.bump_revision();
            }
            (result, events)
        };
        if let Some(handler) = self
            .on_limit
            .lock()
            .expect("agent chain ledger lock poisoned")
            .as_ref()
        {
            for event in events {
                handler(&event);
            }
        }
        result
    }

    pub(super) fn bump_revision(&self) {
        self.revision.send_modify(|revision| *revision += 1);
    }

    pub(super) fn read<T>(&self, f: impl FnOnce(&LedgerState) -> T) -> T {
        f(&self.state.lock().expect("agent chain ledger lock poisoned"))
    }
}
