use wonton_protocol::BotKeeper;

use super::super::confirm::{Audience, Recipients, Refusal, Ticket};
use super::super::{Bus, Draft};

impl Bus {
    /// 把 `acted_by` 的原串换成卡片上的“替谁”：家人经成员记录换成显示名，换成“替某某”；
    /// 主人令牌自己办的不写行。换不出来时保留原串，至少不丢是谁。
    fn with_requester_line(
        &self,
        mut draft: Draft,
        raw: &str,
    ) -> (Draft, Option<wonton_protocol::OnBehalfView>) {
        if raw == "owner_token" {
            return (draft, None);
        }
        let username = raw.split_once("/device:").map(|(username, _)| username);
        let on_behalf = username.and_then(|username| {
            let people = self.people.get()?;
            let member = people
                .members
                .list()
                .into_iter()
                .find(|member| member.username == username)?;
            Some(wonton_protocol::OnBehalfView {
                user_id: member.user_id,
                display_name: member.display_name,
            })
        });
        if on_behalf.is_none() {
            draft.lines.insert(
                0,
                wonton_protocol::CardLine {
                    text: raw.to_owned(),
                    emphasis: false,
                },
            );
        }
        (draft, on_behalf)
    }

    /// Requests an approval from the administrators present when the card is created.
    pub async fn ask_plugin_admin(
        &self,
        requester: String,
        draft: Draft,
    ) -> Result<Ticket, Refusal> {
        let caller = crate::plugin::PluginId::parse("app.wonton.core")
            .expect("core plugin identifier is valid");
        let (draft, on_behalf) = self.with_requester_line(draft, &requester);
        let audience = Audience {
            recipients: Recipients::Admins(self.plugin_admins()),
            on_behalf,
            ..Audience::default()
        };
        self.confirmations.ask_as(&caller, draft, audience).await
    }

    pub(crate) async fn ask_plugin_admin_twice(
        &self,
        requester: String,
        first: Draft,
        second: Draft,
    ) -> Result<(Ticket, Ticket), Refusal> {
        let caller = crate::plugin::PluginId::parse("app.wonton.core")
            .expect("core plugin identifier is valid");
        let (first, on_behalf) = self.with_requester_line(first, &requester);
        let audience = Audience {
            recipients: Recipients::Admins(self.plugin_admins()),
            on_behalf,
            ..Audience::default()
        };
        let first = self
            .confirmations
            .ask_as(&caller, first, audience.clone())
            .await?;
        match self.confirmations.ask_as(&caller, second, audience).await {
            Ok(second) => Ok((first, second)),
            Err(refusal) => {
                self.confirmations
                    .finish(
                        first,
                        wonton_protocol::ConfirmationState::Failed {
                            message: refusal.message(),
                        },
                    )
                    .await;
                Err(refusal)
            }
        }
    }

    /// 这个 Bot 替谁办事：有归属家人的 Bot 换成那个人的显示名，主人和全家共享的 Bot 不写。
    pub(super) fn on_behalf_of(&self, keeper: &BotKeeper) -> Option<wonton_protocol::OnBehalfView> {
        let BotKeeper::User { username } = keeper else {
            return None;
        };
        if username == self.plugins.owner_name() {
            return None;
        }
        let people = self.people.get()?;
        let member = people
            .members
            .list()
            .into_iter()
            .find(|member| &member.username == username)?;
        Some(wonton_protocol::OnBehalfView {
            user_id: member.user_id,
            display_name: member.display_name,
        })
    }
}
