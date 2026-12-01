//! 按角色和进行中轮次给 Agent 工具封顶（ADR-0088 第 5 节、ADR-0083 第 5 节）。
//!
//! 用例按被测行为分在同名子模块，夹具都在 [`common`]。

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use wonton_protocol::{
    AiLevel, AppScope, BotKeeper, BotRef, ChainTurnReport, ConfirmationCard, Permissions, RoleDraft,
};

use super::server;
use super::test_setup::{Setup, setup};
use super::tests::{failed, text};
use super::tool_failure_tests::failure_kind;
use super::{Caller, TurnSender};
use crate::agent_chain::Chains;
use crate::files::test_support::Fixture;
use crate::gateway::agent_chains::AgentChains;
use crate::members::MemberRecord;
use crate::plugin::PluginId;
use crate::plugin::docker::Engine;

const AGENT: &str = "com.example.agent";
const SEARCH: &str = "app-example-notes__search";
const ARCHIVE: &str = "app-example-notes__archive";
const DELETE: &str = "app-example-notes__delete";
const SAVE: &str = "wonton__save_file";

#[path = "ai_level_tests/bot_speaker.rs"]
mod bot_speaker;
#[path = "ai_level_tests/common.rs"]
mod common;
#[path = "ai_level_tests/levels.rs"]
mod levels;
#[path = "ai_level_tests/save.rs"]
mod save;
#[path = "ai_level_tests/senders.rs"]
mod senders;

pub(in crate::mcp) use common::*;
