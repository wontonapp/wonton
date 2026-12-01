//! `wonton__send_message` 的行为测试（ADR-0061 第 9 节）：名单、卡片、批准入队、按收件人放宽。
//!
//! 用例按被测行为分在同名子模块，夹具都在 [`common`]。

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use wonton_protocol::{
    AgentChainStatus, Answer, BotKeeper, BotRef, ChainTurnReport, ConfirmationCategory,
    ConfirmationState,
};

use super::test_setup::{self, Setup};
use super::{AnswerError, Audience, Caller, Draft, TurnSender, cards, chain_card, server};
use crate::gateway::agent_chains::AgentChains;
use crate::members::MemberRecord;
use crate::plugin::PluginId;

#[path = "send_message_tests/binding.rs"]
mod binding;
#[path = "send_message_tests/common.rs"]
mod common;
#[path = "send_message_tests/other_callers.rs"]
mod other_callers;
#[path = "send_message_tests/recipients.rs"]
mod recipients;
#[path = "send_message_tests/stop_chain.rs"]
mod stop_chain;

pub(in crate::mcp) use common::*;
