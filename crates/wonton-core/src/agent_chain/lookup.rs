//! 账本的定点查询：链状态、链代表的人、会话和工具调用认链。

use wonton_protocol::AgentChainStatus;

use super::Chains;
use super::types::ChainSessionInfo;

impl Chains {
    /// 链现在的状态；没有这条链时是 `None`。绑卡之后回查一眼，不必拼整行。
    pub fn status(&self, chain_id: &str) -> Option<AgentChainStatus> {
        self.read(|state| state.chains.get(chain_id).map(|chain| chain.status))
    }

    /// 这条链代表的人（最早说话的那个人）：说话人本身是 Bot 账号时，封顶按他的级别算。
    pub fn chain_user(&self, chain_id: &str) -> Option<String> {
        self.read(|state| state.chains.get(chain_id).map(|chain| chain.user.clone()))
    }

    /// 这个 Bot 眼下活着的那一轮在哪条链上：报出的说话人对得上的候选里挑最近开始的那一轮。
    ///
    /// 说话人认不出（远端好友之类）时不按人过滤，任何活轮次都算候选。
    /// 工具调用自己不带链、也没带会话头（插件没认出这一轮）时靠它把卡片认到链上。挑最近一轮不是硬保证：
    /// 同时开着两轮、报的又是同一个人时分不开，卡片可能认到另一条链，停那条链会把它撤回、这一轮要发再说一句。
    /// 没有活着的轮次就不认——猜错比不认更糟，停链会撤回别人的卡片。
    pub fn live_turn_chain(&self, plugin: &str, bot: &str, sender: Option<&str>) -> Option<String> {
        self.read(|state| {
            state
                .sessions
                .values()
                .filter(|entry| entry.live && entry.bot.plugin_id == plugin && entry.bot.bot == bot)
                .filter(|entry| sender.is_none_or(|sender| entry.sender.as_deref() == Some(sender)))
                .max_by_key(|entry| {
                    state
                        .activity
                        .get(&entry.chain)
                        .copied()
                        .unwrap_or_default()
                })
                .map(|entry| entry.chain.clone())
        })
    }

    /// 按会话找链。
    pub fn session_chain(&self, session: &str) -> Option<ChainSessionInfo> {
        self.read(|state| {
            state.sessions.get(session).map(|entry| ChainSessionInfo {
                session: session.to_owned(),
                chain: entry.chain.clone(),
                bot: entry.bot.clone(),
                layer: entry.layer,
                sender: entry.sender.clone(),
                live: entry.live,
            })
        })
    }
}
