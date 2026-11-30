use wonton_protocol::{BotKeeper, BotRef, ConfirmationRequester, Gate};

use super::super::confirm::{Audience, Recipients, Refusal, Ticket};
use super::super::{Bus, Caller, Draft};
use super::Subject;
use crate::plugin::languages::Languages;

impl Bus {
    /// 卡片的文字用谁的语言（ADR-0043）：发给管理员的（会删工具的、安装的）按主人的语言，其余发给谁按谁的。
    pub(in crate::mcp) fn card_languages(&self, caller: &Caller, subject: Subject) -> Languages {
        let recipient = match subject {
            Subject::ToolDelete => None,
            _ => self.recipient(caller, subject),
        };
        self.languages_for(recipient.as_deref())
    }

    /// 发卡片要的全部：收件人、发起者和核对过的来源会话。卡片不进任何 Matrix 房间，推送发到冻结收件人的设备。
    pub(in crate::mcp) async fn audience(&self, caller: &Caller, subject: Subject) -> Audience {
        let recipient = self.recipient(caller, subject);
        let recipients = match subject {
            // 会删、会覆盖的工具调用按封顶发管理员，谁先答算谁的（ADR-0088 第 5 节）。
            Subject::ToolDelete => Recipients::Admins(self.plugin_admins()),
            Subject::PluginAdmin if self.plugin_install_gate(caller) == Gate::AskAdmin => {
                Recipients::Admins(self.plugin_admins())
            }
            _ => Recipients::Keeper(recipient.clone()),
        };
        let bot = caller.bot.as_ref().and_then(|bot| {
            let account = self.plugins.bot_account(&caller.id, &bot.bot)?;
            Some((bot, account))
        });
        let (requester, origin, on_behalf) = match bot {
            Some((identity, account)) => {
                let shares_home = self.home_room_is_theirs(&identity.keeper, recipient.as_deref());
                let origin = self
                    .checked_origin(caller, &account, shares_home, recipient.as_deref())
                    .await;
                let requester = ConfirmationRequester::Bot {
                    bot: BotRef {
                        plugin_id: caller.id.to_string(),
                        bot: identity.bot.clone(),
                    },
                    user_id: account.user_id,
                };
                let on_behalf = self.on_behalf_of(&identity.keeper);
                (requester, origin, on_behalf)
            }
            None => (
                ConfirmationRequester::Plugin {
                    plugin_id: caller.id.to_string(),
                },
                None,
                None,
            ),
        };
        Audience {
            recipients,
            requester: Some(requester),
            on_behalf,
            origin,
            category: None,
        }
    }

    /// 请冻结收件人确认，等到回答或者过期。卡片认到调用头里的链，停链时随停撤回。
    pub(in crate::mcp) async fn ask_for(
        &self,
        caller: &Caller,
        subject: Subject,
        draft: Draft,
    ) -> Result<Ticket, Refusal> {
        let audience = self.audience(caller, subject).await;
        let (card, answered) = self.confirmations.open_as(&caller.id, draft, audience)?;
        // 停链抢在开卡片和绑卡片之间时，停链那一遍已经收不到这张卡片了：绑上之后回查，是停的就当场撤回。
        if super::super::chain_card::bind_card(self, caller, None, &card.id, "工具卡片").outcome
            == super::super::chain_card::Bound::Withdrawn
        {
            return Err(Refusal::Cancelled);
        }
        self.confirmations.wait(card, answered).await
    }

    /// Bot 的主房间是它和归属人的私聊（共享 Bot 是和主人的）：收件人是这个人时，主房间就是两边都在的房间。
    fn home_room_is_theirs(&self, keeper: &BotKeeper, recipient: Option<&str>) -> bool {
        let owner = self.plugins.owner_name();
        let recipient = recipient.unwrap_or(owner);
        match keeper {
            BotKeeper::User { username } => username == recipient,
            BotKeeper::Household | BotKeeper::Other => recipient == owner,
        }
    }
}
