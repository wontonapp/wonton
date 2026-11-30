//! Agent 从 outbox 装和更新自己写的插件（ADR-0033）：判定、暂存、卡片（最高级两步）、归属和日志。
//! 都不写文案断言：断言错误类别、有没有卡片、副作用。
//!
//! 用例按被测行为分在同名子模块，夹具都在 [`common`]。

use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use wonton_protocol::{Answer, ConfirmationState, PluginTrust};

use super::PolicyChange;
use super::tests::{Setup, failed, setup, text};
use crate::plugin::PluginId;
use crate::plugin::fake_docker::FakeDocker;
use crate::plugin::languages::Languages;

#[path = "agent_install_tests/cards.rs"]
mod cards;
#[path = "agent_install_tests/common.rs"]
mod common;
#[path = "agent_install_tests/install.rs"]
mod install;
#[path = "agent_install_tests/logs.rs"]
mod logs;
#[path = "agent_install_tests/occupancy.rs"]
mod occupancy;
#[path = "agent_install_tests/risky.rs"]
mod risky;
#[path = "agent_install_tests/staging.rs"]
mod staging;
#[path = "agent_install_tests/updates.rs"]
mod updates;

pub(in crate::mcp) use common::*;
