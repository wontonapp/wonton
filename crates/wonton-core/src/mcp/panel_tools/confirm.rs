use std::sync::Arc;

use wonton_protocol::ConfirmationState;

use super::super::cards;
use super::super::{Bus, Caller, ToolFailure};
use super::context::BotContext;
use super::errors::{refused, storage, words};
use crate::l10n;
use crate::plugin::PluginId;
use crate::plugin::languages::Languages;

/// 正在问主人同意时占着这个插件：任务被取消也会在退出时清掉，不留下永远“已经在问”。
pub struct PinCardGuard {
    bus: Arc<Bus>,
    plugin: PluginId,
}

impl PinCardGuard {
    pub fn new(bus: &Arc<Bus>, plugin: &PluginId) -> Result<Self, ToolFailure> {
        let mut pending = bus.pin_cards.lock().expect("钉页卡片表锁中毒");
        if !pending.insert(plugin.clone()) {
            return Err(ToolFailure::new(
                "too_many_pending",
                words(bus, "panel-pin-already-asking", &[]),
            ));
        }
        drop(pending);
        Ok(Self {
            bus: bus.clone(),
            plugin: plugin.clone(),
        })
    }
}

impl Drop for PinCardGuard {
    fn drop(&mut self) {
        self.bus
            .pin_cards
            .lock()
            .expect("钉页卡片表锁中毒")
            .remove(&self.plugin);
    }
}

/// 第一次往主面板钉：请主人确认，等到主人回答。同一个插件同时只问一张。
/// 卡片显示在这个会话里（ADR-0016）：发起者是这个 Bot，来源是它收到调用的房间。
///
/// 卡片认到调用方的链（ADR-0061 第 10 节）：停链时随停撤回，批准了也不再钉。
pub async fn confirm_main(
    bus: &Arc<Bus>,
    caller: &Caller,
    context: &BotContext,
) -> Result<(), ToolFailure> {
    let langs = bus.owner_languages();
    let requester = wonton_protocol::ConfirmationRequester::Bot {
        bot: wonton_protocol::BotRef {
            plugin_id: context.plugin.to_string(),
            bot: context.bot.clone(),
        },
        user_id: bot_user(bus, context)?,
    };
    let origin = Some(wonton_protocol::ConfirmationOrigin {
        room_id: context.room.clone(),
        thread_id: None,
    });
    // 主面板是主人的：卡片发给主人。
    let audience = super::super::Audience {
        on_behalf: None,
        recipients: super::super::Recipients::Keeper(None),
        requester: Some(requester),
        origin,
        category: None,
    };
    let (card, answered) =
        match bus
            .confirmations
            .open_as(&context.plugin, cards_for(&context.name, &langs), audience)
        {
            Ok(opened) => opened,
            Err(refusal) => return Err(refused(&refusal)),
        };
    // 停链抢在开卡片和绑卡片之间时，停链那一遍已经收不到这张卡片了：绑上之后回查，是停的就当场撤回。
    if super::super::chain_card::bind_card(bus, caller, None, &card.id, "钉页卡片").outcome
        == super::super::chain_card::Bound::Withdrawn
    {
        return Err(refused(&super::super::Refusal::Cancelled));
    }
    let ticket = match bus.confirmations.wait(card, answered).await {
        Ok(ticket) => ticket,
        Err(refusal) => return Err(refused(&refusal)),
    };
    bus.confirmations
        .finish(
            ticket,
            ConfirmationState::Succeeded {
                message: l10n::text(&bus.owner_languages(), "panel-pin-allowed", &[]),
            },
        )
        .await;
    Ok(())
}

fn cards_for(name: &str, langs: &Languages) -> super::super::Draft {
    let title = l10n::text(langs, "panel-pin-card-title", &[("bot", name.into())]);
    let note = l10n::text(langs, "panel-pin-card-line", &[]);
    let allow = l10n::text(langs, "chat-choice-allow", &[]);
    let deny = l10n::text(langs, "chat-choice-deny", &[]);
    cards::pin_main(title, note, &allow, &deny)
}

fn bot_user(bus: &Bus, context: &BotContext) -> Result<String, ToolFailure> {
    let entry = bus
        .plugins
        .store()
        .bots()
        .entry(&context.plugin, &context.bot)
        .map_err(storage)?
        .ok_or_else(|| ToolFailure::new("not_found", "Bot 记录不见了"))?;
    Ok(entry.account.user_id)
}
