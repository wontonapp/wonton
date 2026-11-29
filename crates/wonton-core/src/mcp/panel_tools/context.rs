use super::super::{Bus, Caller, ToolFailure, cards};
use super::errors::storage;
use crate::l10n;
use crate::plugin::PluginId;

#[derive(Clone)]
pub struct BotContext {
    pub plugin: PluginId,
    pub bot: String,
    pub name: String,
    pub room: String,
}

pub fn context(bus: &Bus, caller: &Caller) -> Result<BotContext, ToolFailure> {
    let Some(identity) = &caller.bot else {
        return Err(ToolFailure::new(
            "invalid_input",
            l10n::text(
                &bus.owner_languages(),
                "panel-pin-bot-only",
                &[("plugin", caller.id.as_str().into())],
            ),
        ));
    };
    let entry = bus
        .plugins
        .store()
        .bots()
        .entry(&caller.id, &identity.bot)
        .map_err(storage)?
        .ok_or_else(|| {
            ToolFailure::new(
                "not_found",
                l10n::text(
                    &bus.owner_languages(),
                    "panel-pin-bot-missing",
                    &[("bot", identity.bot.as_str().into())],
                ),
            )
        })?;
    let name = bus
        .plugins
        .bot_name(&caller.id, &identity.bot)
        .map(|name| cards::text(&name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| caller.name.clone());
    Ok(BotContext {
        plugin: caller.id.clone(),
        bot: identity.bot.clone(),
        name,
        room: entry.account.home_room,
    })
}
