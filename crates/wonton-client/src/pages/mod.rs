//! 页面栈、我的应用和本机配置（ADR-0095）。
//!
//! 插件页面的重载计数只属于一台服务器，换机后从零开始。读取 home 身份期间固定其快照，
//! 避免把新列表与旧身份组合；页面操作先消费输入，再改栈和我的应用，不能把刚打开的页面当作旧缓存刷新。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use futures_util::StreamExt;
use tokio::sync::watch;
use url::Url;
use wonton_matrix::{LayoutContent, MatrixSession, OwnedRoomId};
use wonton_protocol::{
    BarEntry, BotPanelPin, BotView, ChatViewModel, CoreError, HomeStatus, HomeViewModel,
    LayoutSettings, MAX_PANEL_PAGES, MyAppRef, PagesFailure, PagesProblem, PagesViewModel,
    PanelEntry, PanelItem, PanelScope, PinTarget, PlacedTab, PluginState, PluginsViewModel,
    RoomPanel, TabIcon, TabLoadFailure, TabRef,
};

use crate::home::HomeLink;
use crate::l10n::{CATALOG, language};
use crate::plugins::PluginsLink;
use crate::scope::reuse;
use wonton_l10n::l10n;

mod actions;
mod add_url;
mod bot;
pub(crate) mod bridge;
pub(crate) mod color;
mod commit;
mod content;
pub use content::ContentPageSubscription;
mod layout;
use layout::*;
mod link;
pub(crate) use link::PagesLink;
pub(crate) mod media;
pub(crate) mod media_permission;
use media_permission::{PendingMediaPrompt, clear_gone_prompt};
mod panel;
mod panel_view;
use panel_view::*;
mod pins;
use pins::PinAction;
mod publish;
mod reload;
use reload::*;
mod room_panels;
pub(crate) use room_panels::RoomPanelView;
mod state;
use state::*;
mod sync;
mod util;
use util::{invalid, lock};
mod view;
use view::*;
mod widget;

#[cfg(test)]
mod tests;
