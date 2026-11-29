//! Role-based app management through real MCP confirmations, with FakeDocker side effects.
//!
//! 各行为分在同名子模块，共用的角色、成员和卡片夹具在 `common`。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use serde_json::json;
use wonton_protocol::{
    Answer, BotKeeper, CardAudience, CardChoice, ConfirmationCard, ConfirmationState, Gate,
    MemberStatus, Permissions, RoleDraft,
};

use super::agent_install_tests::{INSTALL, bench, plain, plain_root};
use super::test_setup::{Setup, official_package, setup, setup_optional};
use super::tests::failed;
use super::tool_failure_tests::failure_kind;
use super::{AnswerError, Bus, Caller, Confirmations, Draft, Notifier, Refusal};
use crate::members::MemberRecord;
use crate::plugin::fake_docker::FakeDocker;
use crate::plugin::languages::Languages;
use crate::plugin::{PluginId, PluginPackage};

#[path = "install_gate_tests/ask_admin.rs"]
mod ask_admin;
#[path = "install_gate_tests/callers.rs"]
mod callers;
#[path = "install_gate_tests/common.rs"]
mod common;
#[path = "install_gate_tests/delivery.rs"]
mod delivery;
#[path = "install_gate_tests/directory.rs"]
mod directory;
#[path = "install_gate_tests/frozen.rs"]
mod frozen;
#[path = "install_gate_tests/gates.rs"]
mod gates;
#[path = "install_gate_tests/official.rs"]
mod official;
#[path = "install_gate_tests/permissions.rs"]
mod permissions;

pub(in crate::mcp) use common::*;
