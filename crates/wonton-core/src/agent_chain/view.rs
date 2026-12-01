//! App 的链列表和单条详情行。

use wonton_protocol::{AgentChainBot, AgentChainRow, AgentChainStatus, AgentChainsViewModel};

use super::Chains;
use super::state::LedgerState;
use super::store;

impl Chains {
    /// App 的链列表：还在跑的（`Running`、到上限等回答的 `LimitReached`）按最近活动排。
    /// 链上最后那轮报了 End 就记成 `Ended`、从这里下去，停了和做完的留给详情（[`Chains::row`]）。
    /// `can_stop` 恒为真——哪些人看得见、能停（链代表和各 Bot 的归属人）由第 3 块按归属过滤。
    pub fn view(&self) -> AgentChainsViewModel {
        let revision = *self.revision.borrow();
        let mut view = self.read(|state| {
            let mut rows: Vec<(u64, AgentChainRow)> = state
                .chains
                .values()
                .filter(|chain| {
                    matches!(
                        chain.status,
                        AgentChainStatus::Running | AgentChainStatus::LimitReached
                    )
                })
                .map(|chain| {
                    let tick = state.activity.get(&chain.chain).copied().unwrap_or(0);
                    (tick, build_row(state, chain))
                })
                .collect();
            rows.sort_by_key(|(tick, _)| std::cmp::Reverse(*tick));
            AgentChainsViewModel {
                chains: rows.into_iter().map(|(_, row)| row).collect(),
                revision,
                action_failure: None,
            }
        });
        // 读者拿到的版本不能比列表旧：读守着一把锁，期间的提交已经生效。
        view.revision = view.revision.max(*self.revision.borrow());
        view
    }

    /// 单条链（任意状态，App 的链详情用）。
    pub fn row(&self, chain_id: &str) -> Option<AgentChainRow> {
        self.read(|state| {
            state
                .chains
                .get(chain_id)
                .map(|chain| build_row(state, chain))
        })
    }
}

fn build_row(state: &LedgerState, chain: &store::StoredChain) -> AgentChainRow {
    let open = !matches!(
        chain.status,
        AgentChainStatus::Stopped | AgentChainStatus::Ended
    );
    AgentChainRow {
        live: open
            && state
                .sessions
                .values()
                .any(|entry| entry.live && entry.chain == chain.chain),
        chain: chain.chain.clone(),
        user: chain.user.clone(),
        origin: chain.origin.clone(),
        bots: chain
            .bots
            .iter()
            .map(|entry| AgentChainBot {
                bot: entry.bot.clone(),
                layer: entry.layer,
            })
            .collect(),
        rounds: chain.rounds,
        status: chain.status,
        can_stop: true,
    }
}
