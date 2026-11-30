//! Bot 往面板钉页（#35）和 MCP Apps 的转发：房间不问、主面板问一次、上限、列表、取消、工具可见性。
//!
//! 用例按被测行为分在同名子模块，夹具都在 [`common`]。

use std::time::Duration;

use serde_json::{Value, json};
use wonton_protocol::{
    AgentChainStatus, Answer, BotKeeper, BotRef, ChainTurnReport, ConfirmationState, PanelScope,
    TOOL_CALL_CAPABILITIES_META, TOOL_CALL_USER_META,
};

use super::test_setup::setup_with_upstreams;
use super::upstream::Upstreams;
use super::{AnswerError, Bus, Caller};
use crate::gateway::agent_chains::AgentChains;
use crate::http::HttpClient;
use crate::matrix::Matrix;
use crate::plugin::PluginId;
use crate::plugin::bots::BotEntry;

#[path = "panel_tests/apps.rs"]
mod apps;
#[path = "panel_tests/chain.rs"]
mod chain;
#[path = "panel_tests/common.rs"]
mod common;
#[path = "panel_tests/list_unpin.rs"]
mod list_unpin;
#[path = "panel_tests/main_consent.rs"]
mod main_consent;
#[path = "panel_tests/room_pins.rs"]
mod room_pins;

pub(in crate::mcp) use common::*;
