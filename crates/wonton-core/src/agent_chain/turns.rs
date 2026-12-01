//! Bot 插件的一轮怎么落到链上（ADR-0061 第 10 节，第 8 块的叫回在这接）：续到已有链还是开新链、
//! 记轮数、登记会话。检查和记账在 `layers`、`budget`，这里只管顺序和登记。

use wonton_protocol::{
    AgentChainStatus, BotRef, ChainTurnGrant, ChainTurnReport, ConfirmationOrigin,
};

use super::store;
use super::{ChainLedgerError, Chains, LedgerState, LiveTurn, SessionEntry};
use super::{budget, layers, stop, turns, wake};

impl Chains {
    /// 这个 Bot 当前进行中的轮次（还没 End、链没停）：联邦线按它算这个 Bot 此刻在跟谁说话。
    /// 说话人是登记时报的，链代表的人可能更早。
    pub fn live_turns(&self, bot: &BotRef) -> Vec<LiveTurn> {
        let mut turns = self.read(|state| {
            state
                .sessions
                .iter()
                .filter(|(_, entry)| {
                    entry.live
                        && &entry.bot == bot
                        && state.chains.get(&entry.chain).is_some_and(|chain| {
                            !matches!(
                                chain.status,
                                AgentChainStatus::Stopped | AgentChainStatus::Ended
                            )
                        })
                })
                .filter_map(|(session, entry)| {
                    Some(LiveTurn {
                        chain: entry.chain.clone(),
                        session: session.clone(),
                        sender: entry.sender.clone()?,
                    })
                })
                .collect::<Vec<_>>()
        });
        turns.sort_by(|a, b| a.chain.cmp(&b.chain).then(a.session.cmp(&b.session)));
        turns
    }

    /// Bot 插件的一轮开始（`POST /agent/chains` 的 start 报告）：按触发消息的唤醒标签沿用原链，
    /// 沿用不上就开新链（发起的 Bot 记在第 1 层）。拿到 [`ChainTurnGrant`] 才发 prompt，
    /// 轮数在拿到的那一刻记。说话人是不是这个 Bot 听的人归第 3 块核，账本只记。
    /// `mentioner` 是说话人是链上 Bot 时的那个 Bot（第 8 块：被点名的 Bot 用它的层进链）；
    /// `chain_user` 是链代表的人——说话的人，或点名 Bot 的归属人。
    pub fn start_turn(
        &self,
        bot: BotRef,
        report: ChainTurnReport,
        mentioner: Option<BotRef>,
        chain_user: String,
    ) -> Result<ChainTurnGrant, ChainLedgerError> {
        let ChainTurnReport::Start {
            session,
            room,
            thread,
            sender,
            event_id,
        } = report
        else {
            return Err(ChainLedgerError::Invalid(
                "start_turn 只收 start 报告；end 走 end_session".into(),
            ));
        };
        self.mutate(|state| {
            let origin = ConfirmationOrigin {
                room_id: room,
                thread_id: thread,
            };
            match wake::lookup(state, &event_id) {
                Some(chain_id) => turns::continue_round(
                    state,
                    &chain_id,
                    &bot,
                    &session,
                    &sender,
                    mentioner.as_ref(),
                ),
                None => turns::open_chain(
                    state,
                    chain_user,
                    &sender,
                    origin,
                    store::ChainBotEntry { bot, layer: 1 },
                    &session,
                ),
            }
        })
    }

    /// 一轮结束（Bot 插件的 end 报告、网关侧会话完结）。End 对被拒的轮也会报，
    /// 没登记的会话静默忽略。
    ///
    /// 最后一轮结束说明这条链上没有在跑的轮次了：没到上限的链记成 `Ended`，从 App 的列表里下去；
    /// 点名叫它会回到 `Running`（见 `turns`），停下来的链仍能停下来。到上限的留 `LimitReached`
    /// 等卡片回答，“再给一份”靠它找链。
    pub fn end_session(&self, session: &str) {
        let mut state = self.state.lock().expect("agent chain ledger lock poisoned");
        let Some(entry) = state.sessions.get_mut(session) else {
            return;
        };
        if !std::mem::take(&mut entry.live) {
            return;
        }
        let chain_id = entry.chain.clone();
        if state
            .sessions
            .values()
            .any(|other| other.live && other.chain == chain_id)
        {
            return;
        }
        if let Some(chain) = state.chains.get_mut(&chain_id)
            && chain.status == AgentChainStatus::Running
        {
            chain.status = AgentChainStatus::Ended;
        }
        // 列表这一行不再算在跑：App 靠版本变化收起停止钮。
        self.bump_revision();
    }
}

/// 一轮续到已有的链：检查（已停、到上限）→ 记轮数（到轮数上限的那一下就地翻转）→
/// 登记会话。被拒的轮不登记会话，但翻转要提交——"再给一份"靠它。
/// 被点名的 Bot 不在链上时用点名者的层进链（不加层，轮数照记）。
pub(super) fn continue_round(
    state: &mut LedgerState,
    chain_id: &str,
    bot: &BotRef,
    session: &str,
    sender: &str,
    mentioner: Option<&BotRef>,
) -> Result<ChainTurnGrant, ChainLedgerError> {
    let (layer, new_bot) = {
        let chain = state
            .chains
            .get(chain_id)
            .ok_or_else(|| ChainLedgerError::UnknownChain(chain_id.to_owned()))?;
        layers::reject_if_closed(chain).map_err(ChainLedgerError::Rejected)?;
        let layer = match state.sessions.get(session) {
            Some(entry) if entry.chain == chain_id && entry.bot == *bot => entry.layer,
            _ => layers::turn_layer(chain, bot, mentioner).map_err(ChainLedgerError::Rejected)?,
        };
        (layer, layers::layer_of(chain, bot).is_none())
    };
    // 同一会话的重复 start（响应丢了重试）：幂等重发，不重复记轮。
    if let Some(existing) = state.sessions.get(session)
        && existing.chain == chain_id
        && existing.bot == *bot
        && existing.live
    {
        return Ok(ChainTurnGrant {
            chain: chain_id.to_owned(),
            layer: existing.layer,
        });
    }
    state.dirty = true;
    {
        let chain = state.chains.get_mut(chain_id).expect("链刚查过");
        budget::count_round(chain, &mut state.events).map_err(ChainLedgerError::Rejected)?;
        // 被拒的轮不加轮数也不入列；走到这里的 Bot 已经过了层数检查，这轮记上了它才入列。
        if new_bot {
            layers::admit_bot(chain, bot, layer);
        }
        // 点名把做完的链叫回来：又有一轮在跑，回到列表。
        if chain.status == AgentChainStatus::Ended {
            chain.status = AgentChainStatus::Running;
        }
    }
    bind_session(
        state,
        chain_id,
        session,
        store::ChainBotEntry {
            bot: bot.clone(),
            layer,
        },
        Some(sender),
    )?;
    stop::bump_activity(state, chain_id);
    Ok(ChainTurnGrant {
        chain: chain_id.to_owned(),
        layer,
    })
}

/// 开一条新链：首个 Bot 的层由入口核对后给出，开链那刻记一轮（start 就是 prompt 的开始）。
/// `user` 是链代表的人；`sender` 是实际说话人，点名的 Bot 说话时两者不同。
pub(super) fn open_chain(
    state: &mut LedgerState,
    user: String,
    sender: &str,
    origin: ConfirmationOrigin,
    first: store::ChainBotEntry,
    session: &str,
) -> Result<ChainTurnGrant, ChainLedgerError> {
    if let Some(existing) = state.sessions.get(session) {
        // 会话每轮重新登记（同一会话的下一句话是另一条链，start 的契约）；
        // 上一轮没报 end 就来登记下一轮是调用方的错。
        if existing.live {
            return Err(ChainLedgerError::Invalid(format!(
                "会话 {session} 已登记在别的链上"
            )));
        }
    }
    let chain_id = new_chain_id();
    let sender = Some(sender.to_owned());
    let mut chain = store::StoredChain {
        chain: chain_id.clone(),
        user,
        origin,
        bots: Vec::new(),
        limits: state.default_limits,
        rounds: 0,
        status: AgentChainStatus::Running,
        limit_kind: None,
        limit_events: 0,
    };
    let store::ChainBotEntry { bot, layer } = first;
    layers::admit_bot(&mut chain, &bot, layer);
    budget::count_round(&mut chain, &mut state.events).map_err(ChainLedgerError::Rejected)?;
    state.chains.insert(chain_id.clone(), chain);
    state.dirty = true;
    bind_session(
        state,
        &chain_id,
        session,
        store::ChainBotEntry {
            bot: bot.clone(),
            layer,
        },
        sender.as_deref(),
    )?;
    stop::bump_activity(state, &chain_id);
    Ok(ChainTurnGrant {
        chain: chain_id,
        layer,
    })
}

/// 登记会话，每轮重新登记、覆盖旧登记（上一轮必须已报 end）。
fn bind_session(
    state: &mut LedgerState,
    chain_id: &str,
    session: &str,
    first: store::ChainBotEntry,
    sender: Option<&str>,
) -> Result<(), ChainLedgerError> {
    let store::ChainBotEntry { bot, layer } = first;
    let entry = SessionEntry {
        chain: chain_id.to_owned(),
        bot: bot.clone(),
        layer,
        sender: sender.map(str::to_owned),
        live: true,
    };
    if state
        .sessions
        .get(session)
        .is_some_and(|existing| existing.live)
    {
        return Err(ChainLedgerError::Invalid(format!(
            "会话 {session} 的上一轮还没报 end"
        )));
    }
    state.sessions.insert(session.to_owned(), entry);
    Ok(())
}

/// 128 位随机的链 ID（ADR-0061 第 10 节），32 个十六进制字符。
fn new_chain_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("操作系统随机数源不可用");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
