//! 安装行的测试：按行为分在同名子模块，共用的插件、任务和预览夹具留在 `common`。

use std::collections::HashMap;
use std::time::{Duration, Instant};

use wonton_protocol::{
    BotInstallRow, BotInstallState, ChatLayout, InstallPreview, InstallProgress, InstallStage,
    InstalledPlugin, InstalledPlugins, PluginChat, PluginFailure, PluginHealth, PluginOperation,
    PluginState, PluginTask, PluginTaskState, RoomMembership, RoomRow,
};

use super::{SETTLE, rows::rows};
use crate::plugins::PluginsLink;

mod chat;
mod common;
mod dedup;
mod failure;
mod filter;
mod installing;
mod settle;
mod tasks;

use common::*;
