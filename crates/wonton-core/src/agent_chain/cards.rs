//! 带链的卡片：登记和了结（停链时随活会话一起交出撤回）。

use super::{ChainCard, ChainLedgerError, Chains};

impl Chains {
    /// 登记一张带这条链的卡片（发消息卡片、权限卡片、上限卡片、插件工具卡片），停链时随活会话一起交出撤回。
    pub fn bind_card(&self, chain_id: &str, card_id: &str) -> Result<(), ChainLedgerError> {
        let mut state = self.state.lock().expect("agent chain ledger lock poisoned");
        if !state.chains.contains_key(chain_id) {
            return Err(ChainLedgerError::UnknownChain(chain_id.to_owned()));
        }
        if state.cards.contains_key(card_id) {
            return Err(ChainLedgerError::Invalid(format!("卡片 {card_id} 已登记")));
        }
        state.cards.insert(
            card_id.to_owned(),
            ChainCard {
                chain: chain_id.to_owned(),
                answered: false,
            },
        );
        Ok(())
    }

    /// 卡片有了答案（批了、拒了、过期）：不再是待答，停链不再撤回它。
    pub fn resolve_card(&self, card_id: &str) -> Result<(), ChainLedgerError> {
        let mut state = self.state.lock().expect("agent chain ledger lock poisoned");
        state
            .cards
            .get_mut(card_id)
            .ok_or_else(|| ChainLedgerError::UnknownCard(card_id.to_owned()))?
            .answered = true;
        Ok(())
    }
}
