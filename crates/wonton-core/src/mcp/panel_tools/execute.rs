use std::collections::HashSet;
use std::sync::Arc;

use rmcp::model::JsonObject;
use serde_json::{Value, json};
use wonton_protocol::{
    BotPanelPin, BotPanelPins, LAYOUT_EVENT, MAX_PANEL_PAGES, PanelScope, ROOM_PANEL_EVENT, TabRef,
};

use super::super::{Bus, Caller, ToolFailure};
use super::args::{locate, page, scope_of, target};
use super::confirm::{PinCardGuard, confirm_main};
use super::context::{BotContext, context};
use super::errors::{not_pinned, storage, words};
use crate::bot_activity::Guard;
use crate::l10n;
use crate::plugin::pins::PanelPin;
use crate::secret::random_token;

/// 面板里已经有几种页面：用户账号数据里的加上所有 Bot 钉的。按页面去重（同一个页面不重复占名额）。
async fn taken(bus: &Bus, scope: &PanelScope) -> Result<HashSet<TabRef>, ToolFailure> {
    let mut pages = HashSet::new();
    for pins in bus
        .plugins
        .store()
        .pins()
        .all()
        .map_err(storage)?
        .into_values()
    {
        for entry in pins.bots.into_values() {
            pages.extend(
                entry
                    .pins
                    .into_iter()
                    .filter(|pin| pin.scope == *scope)
                    .map(|pin| pin.tab),
            );
        }
    }
    pages.extend(user_pages(bus, scope).await?);
    Ok(pages)
}

/// 用户自己放的页面：主面板在全局账号数据，房间面板在房间账号数据。读不到时如实报错，不当作空。
async fn user_pages(bus: &Bus, scope: &PanelScope) -> Result<Vec<TabRef>, ToolFailure> {
    let cards = bus
        .cards()
        .map_err(|e| ToolFailure::new("service_unavailable", e))?;
    let langs = bus.owner_languages();
    let Some(matrix) = cards.matrix.clone() else {
        return Err(ToolFailure::new(
            "service_unavailable",
            l10n::text(
                &langs,
                "panel-pin-matrix",
                &[("error", "核心没有接上 Matrix".into())],
            ),
        ));
    };
    let login = matrix
        .login(&cards.owner, "Wonton 核心（读面板）")
        .await
        .map_err(|e| {
            ToolFailure::new(
                "service_unavailable",
                l10n::text(
                    &langs,
                    "panel-pin-matrix",
                    &[("error", e.to_string().into())],
                ),
            )
        })?;
    let session = matrix.session(&login);
    let read = match scope {
        PanelScope::Main => session.account_data(LAYOUT_EVENT).await,
        PanelScope::Room { room_id } => session.room_account_data(room_id, ROOM_PANEL_EVENT).await,
    };
    let _ = session.logout().await;
    let value = read
        .map_err(|e| ToolFailure::new("service_unavailable", e.to_string()))?
        .unwrap_or(Value::Null);
    let tabs = match scope {
        PanelScope::Main => value["panel"].as_array().map(|entries| {
            entries
                .iter()
                .filter_map(|entry| serde_json::from_value(entry["tab"].clone()).ok())
                .collect()
        }),
        PanelScope::Room { .. } => value["pages"].as_array().map(|entries| {
            entries
                .iter()
                .filter_map(|entry| serde_json::from_value(entry["tab"].clone()).ok())
                .collect()
        }),
    };
    Ok(tabs.unwrap_or_default())
}

fn existing<'a>(
    entry: &'a mut crate::plugin::pins::BotPins,
    scope: &PanelScope,
    tab: &TabRef,
) -> Option<&'a mut PanelPin> {
    entry
        .pins
        .iter_mut()
        .find(|pin| pin.scope == *scope && pin.tab == *tab)
}

fn count_of(pages: &HashSet<TabRef>) -> usize {
    pages.len()
}

pub async fn pin(
    bus: &Arc<Bus>,
    caller: &Caller,
    args: &JsonObject,
    activity: Guard,
) -> Result<Value, ToolFailure> {
    let context = context(bus, caller)?;
    let target = target(args)?;
    let scope = scope_of(&context, &target);
    let (tab, fallback) = page(bus, args)?;
    let title = args
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_owned)
        .unwrap_or(fallback);
    let attention = args
        .get("attention")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    drop(activity);
    let store = bus.plugins.store().pins();
    let record = store.load(&context.plugin).map_err(storage)?;
    let bot = context.bot.clone();
    let updated = store
        .with(&context.plugin, |record| {
            let entry = record.bots.entry(bot.clone()).or_default();
            if let Some(pin) = existing(entry, &scope, &tab) {
                pin.title = title.clone();
                pin.attention = attention;
                return Some(pin.clone());
            }
            None
        })
        .map_err(storage)?;
    if let Some(pin) = updated {
        return Ok(json!({
            "id": pin.id,
            "updated": true,
            "title": pin.title,
            "attention": pin.attention,
        }));
    }
    let mut pages = taken(bus, &scope).await?;
    if count_of(&pages) >= MAX_PANEL_PAGES {
        return Err(ToolFailure::new(
            "panel_full",
            words(bus, "panel-pin-full", &[("max", MAX_PANEL_PAGES.into())]),
        ));
    }
    pages.insert(tab.clone());
    let consented = record
        .bots
        .get(&context.bot)
        .is_some_and(|entry| entry.main_consent);
    let needs_consent = target == "main" && !consented;
    let pin = PanelPin {
        id: random_token(),
        scope: scope.clone(),
        tab,
        title,
        attention,
    };
    let answer = json!({
        "id": pin.id,
        "target": target,
        "scope": scope,
        "title": pin.title,
        "attention": pin.attention,
        "count": pages.len(),
    });
    if !needs_consent {
        save_pin(bus, &context, pin, false).await?;
        return Ok(answer);
    }
    // 同意要等主人：放进独立任务，Agent 断开、这次调用被取消时卡片照样等，答应后页面照样钉上。
    let bus = bus.clone();
    let caller = caller.clone();
    let context = context.clone();
    let task = tokio::spawn(async move {
        let _guard = PinCardGuard::new(&bus, &context.plugin)?;
        confirm_main(&bus, &caller, &context).await?;
        save_pin(&bus, &context, pin, true).await?;
        Ok(answer)
    });
    task.await
        .map_err(|e| ToolFailure::new("internal", format!("钉页的确认意外中止：{e}")))?
}

/// 把钉页写进记录：同一页面已经在了就更新，否则追加；`consented` 时同时记下同意。
async fn save_pin(
    bus: &Bus,
    context: &BotContext,
    pin: PanelPin,
    consented: bool,
) -> Result<(), ToolFailure> {
    let bot = context.bot.clone();
    bus.plugins
        .store()
        .pins()
        .with(&context.plugin, |record| {
            let entry = record.bots.entry(bot).or_default();
            if consented {
                entry.main_consent = true;
            }
            if let Some(found) = existing(entry, &pin.scope, &pin.tab) {
                found.title = pin.title.clone();
                found.attention = pin.attention;
            } else {
                entry.pins.push(pin);
            }
        })
        .map_err(storage)
}

pub fn unpin(bus: &Arc<Bus>, caller: &Caller, args: &JsonObject) -> Result<Value, ToolFailure> {
    let context = context(bus, caller)?;
    let target = target(args)?;
    let scope = scope_of(&context, &target);
    let tab = locate(args)?;
    let store = bus.plugins.store().pins();
    let bot = context.bot.clone();
    let removed = store
        .with(&context.plugin, |record| {
            let Some(entry) = record.bots.get_mut(&bot) else {
                return false;
            };
            let before = entry.pins.len();
            entry
                .pins
                .retain(|pin| pin.scope != scope || pin.tab != tab);
            entry.pins.len() != before
        })
        .map_err(storage)?;
    if !removed {
        return Err(not_pinned(bus));
    }
    Ok(json!({"removed": true}))
}

pub fn list(bus: &Arc<Bus>, caller: &Caller) -> Result<Value, ToolFailure> {
    let context = context(bus, caller)?;
    let record = bus
        .plugins
        .store()
        .pins()
        .load(&context.plugin)
        .map_err(storage)?;
    let entry = record.bots.get(&context.bot).cloned().unwrap_or_default();
    let main_consent = entry.main_consent;
    let pins: Vec<BotPanelPin> = entry
        .pins
        .into_iter()
        .map(|pin| BotPanelPin {
            id: pin.id,
            scope: pin.scope,
            tab: pin.tab,
            title: pin.title,
            attention: pin.attention,
            plugin_id: context.plugin.as_str().to_owned(),
            bot: context.bot.clone(),
            name: context.name.clone(),
        })
        .collect();
    serde_json::to_value(BotPanelPins {
        pins,
        consents: vec![wonton_protocol::BotPinOwner {
            plugin_id: context.plugin.as_str().to_owned(),
            bot: context.bot.clone(),
            name: context.name.clone(),
            main_consent,
        }],
    })
    .map_err(|e| ToolFailure::new("storage", e.to_string()))
}
