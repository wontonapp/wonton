use wonton_protocol::{AiLevel, BotKeeper, BotRef, MemberStatus};

use super::super::{Bus, Caller, TurnSender};
use super::origin::localpart;
use crate::ai_level::{lower, strict_ai};

impl Bus {
    /// 一个人的 AI 动手级别（ADR-0088 第 5 节“谁让 Bot 做的事，按谁的角色封顶”）：主人不受角色约束，
    /// 其余按角色；人查不到、角色查不到、取值不认识时按最严并记日志，不按最松的放行。
    pub(crate) fn person_ai(&self, username: &str) -> AiLevel {
        crate::ai_level::person_ai(
            self.plugins.owner_name(),
            self.people
                .get()
                .map(|people| (&*people.members, &*people.roles)),
            username,
        )
    }

    /// 这次调用的封顶（ADR-0088 第 5 节、ADR-0083 第 5 节）：报了说话人按这个人算；没报时按进行中的轮次里
    /// 级别最低的人算；两样都没有（[`Self::speaker_missing`]）按只读。没有 Bot 的工具插件按主人的自动化算。
    /// 说话人本身是本机 Bot 的账号时按它那轮所在链的发起人算（ADR-0061 第 10 节）。
    ///
    /// 说不出替谁办事时不按 Bot 归属人或共享 Bot 的能用人算：插件取不到身份不带头、开链失败没报上轮次，
    /// 这一轮就会拿到归属人（主人的 Bot 就是主人）的权限，等于身份升级。按只读失败即停，Agent 照实转告。
    pub(crate) fn ai_cap(&self, caller: &Caller) -> AiLevel {
        if let Some(level) = caller.ai_level {
            return strict_ai(level);
        }
        let Some(bot) = &caller.bot else {
            return AiLevel::SelfConfirms;
        };
        if let Some(sender) = &caller.sender {
            return match sender {
                TurnSender::Local(user_id) => {
                    if self.plugins.bot_by_user(user_id).is_some() {
                        self.bot_speaker_ai(caller, user_id)
                    } else {
                        localpart(user_id)
                            .map_or(AiLevel::ReadOnly, |username| self.person_ai(username))
                    }
                }
                TurnSender::Unknown => AiLevel::ReadOnly,
            };
        }
        match &bot.keeper {
            BotKeeper::User { .. } | BotKeeper::Household => {
                let turns = self.live_turn_ais(caller);
                turns.into_iter().reduce(lower).unwrap_or_else(|| {
                    tracing::warn!(
                        plugin = caller.id.as_str(),
                        "这次调用没说替谁办事（没带说话人请求头，也没有进行中的轮次），AI 动手按只读封顶"
                    );
                    AiLevel::ReadOnly
                })
            }
            BotKeeper::Other => {
                tracing::warn!(
                    plugin = caller.id.as_str(),
                    "认不出 Bot 的归属人，AI 动手按只读封顶"
                );
                AiLevel::ReadOnly
            }
        }
    }

    /// 说话的人本身是本机 Bot 的账号（Bot 之间传话）：按它那一轮所在链的发起人算。先看这次调用认下的链，
    /// 认不下时看它其余的进行中轮次，几轮分不清时取最严。找不到链、链代表认不出时按只读。
    fn bot_speaker_ai(&self, caller: &Caller, sender: &str) -> AiLevel {
        let Some(chains) = self.agent_chains.get() else {
            return AiLevel::ReadOnly;
        };
        let ledger = chains.ledger();
        let Some(bot) = caller.bot.as_ref().map(|identity| BotRef {
            plugin_id: caller.id.to_string(),
            bot: identity.bot.clone(),
        }) else {
            return AiLevel::ReadOnly;
        };
        let turns: Vec<_> = ledger
            .live_turns(&bot)
            .into_iter()
            .filter(|turn| turn.sender == sender)
            .collect();
        let picked: Vec<_> = match caller.chain.as_deref() {
            Some(chain) if turns.iter().any(|turn| turn.chain == chain) => {
                turns.iter().filter(|turn| turn.chain == chain).collect()
            }
            _ => turns.iter().collect(),
        };
        picked
            .into_iter()
            .filter_map(|turn| ledger.chain_user(&turn.chain))
            .map(|user| {
                localpart(&user).map_or(AiLevel::ReadOnly, |username| self.person_ai(username))
            })
            .reduce(lower)
            .unwrap_or(AiLevel::ReadOnly)
    }

    /// 进行中的轮次各自代表的级别。说话的人认不出时按最严，不用链代表的人替代（ChainSessionInfo 的 `sender`
    /// 是这条轮次的说话人；认不清时不能按更松的链身份放行）。
    fn live_turn_ais(&self, caller: &Caller) -> Vec<AiLevel> {
        let Some(chains) = self.agent_chains.get() else {
            return Vec::new();
        };
        let ledger = chains.ledger();
        let Some(bot) = caller.bot.as_ref().map(|identity| BotRef {
            plugin_id: caller.id.to_string(),
            bot: identity.bot.clone(),
        }) else {
            return Vec::new();
        };
        ledger
            .live_turns(&bot)
            .into_iter()
            .map(|turn| {
                let Some(username) = localpart(&turn.sender) else {
                    tracing::warn!(
                        plugin = caller.id.as_str(),
                        sender = turn.sender.as_str(),
                        "认不出这轮说话的人，AI 动手按只读封顶"
                    );
                    return AiLevel::ReadOnly;
                };
                self.person_ai_option(username).unwrap_or_else(|| {
                    tracing::warn!(
                        plugin = caller.id.as_str(),
                        sender = turn.sender.as_str(),
                        "认不出这轮说话的人，AI 动手按只读封顶"
                    );
                    AiLevel::ReadOnly
                })
            })
            .collect()
    }

    /// 有 Bot 记录的调用方说不出这次替谁办事：没报说话人，这个 Bot 也没有进行中的轮次。
    pub(in crate::mcp) fn speaker_missing(&self, caller: &Caller) -> bool {
        caller.bot.is_some() && caller.sender.is_none() && self.live_turn_ais(caller).is_empty()
    }

    /// 封顶只读时的拒绝（权限缺失）。说不出替谁办事的写明这一点，Agent 能照实转告，不当成角色不够。
    pub(in crate::mcp) fn read_only_refusal(
        &self,
        caller: &Caller,
        refused: &str,
    ) -> super::super::ToolFailure {
        let why = if self.speaker_missing(caller) {
            "这次调用没说替谁办事（没带说话人请求头，也没有进行中的轮次），AI 动手按只读"
        } else {
            "这次的 AI 动手级别是只读"
        };
        super::super::ToolFailure::new("permission_denied", format!("{why}，{refused}，没有执行"))
    }

    fn person_ai_option(&self, username: &str) -> Option<AiLevel> {
        let known = username == self.plugins.owner_name()
            || self
                .people
                .get()
                .and_then(|people| people.members.get(username))
                .is_some_and(|member| {
                    matches!(member.status, MemberStatus::Invited | MemberStatus::Joined)
                });
        known.then(|| self.person_ai(username))
    }
}
