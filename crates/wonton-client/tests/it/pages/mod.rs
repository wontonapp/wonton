//! 页面行为测试：只经由 ClientCore 和 Action 驱动，插件管理接口由本机假核心提供。

mod bar_settings;
mod common;
use common::*;
mod default_bar;
mod layout;
mod load;
mod media_permission;
mod my_apps;
mod my_apps_rows;
mod plugin_states;
mod polling;
mod revision;
mod stack;
mod state;
mod stopped;
mod subscription;
mod support;
mod switch;

use std::time::{Duration, Instant};

use crate::plugins::rig::{FakeHome, Rig, installed};
use support::{assert_invalid, item, page, tab, web_plugin};
use wonton_client::{
    Action, BarEntry, CoreError, HomeStatus, InstalledPlugin, MAX_BAR_ITEMS, MyAppRef, OpenPage,
    PageAction, PagesViewModel, PanelScope, PlacedTab, PluginHealth, PluginImage, PluginState,
    TabIcon, TabLayout, TabLoadFailure, TabRef, TabState,
};
