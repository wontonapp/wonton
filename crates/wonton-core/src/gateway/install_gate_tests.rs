//! 装卸的角色门槛（ADR-0088）：AskAdmin 发卡片给所有管理员并等回答，拒绝 403、过期 408、
//! 不能装 403 permission_required。安装走 FakeDocker，卡片用真的确认流程。
//!
//! 各行为分在同名子模块，共用的夹具在 `common`。

use hyper::{Method, StatusCode};
use iroh::SecretKey;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::TunnelPeer;
use super::family_tests::{self, send_as};
use super::tests::{CORE, Harness, WHOAMI};
use crate::members::MemberRecord;
use crate::plugin::languages::Languages;

use common::*;

#[path = "install_gate_tests/access_change.rs"]
mod access_change;
#[path = "install_gate_tests/asking.rs"]
mod asking;
#[path = "install_gate_tests/audience.rs"]
mod audience;
#[path = "install_gate_tests/common.rs"]
mod common;
#[path = "install_gate_tests/denying.rs"]
mod denying;
#[path = "install_gate_tests/upgrade_asking.rs"]
mod upgrade_asking;

#[path = "install_nvme_gate_tests.rs"]
mod install_nvme_gate_tests;

#[path = "install_gate_owner_tests.rs"]
mod install_gate_owner_tests;

#[path = "install_gate_card_tests.rs"]
mod install_gate_card_tests;

#[path = "install_gate_upgrade_tests.rs"]
mod install_gate_upgrade_tests;

#[path = "install_gate_highest_tests.rs"]
mod install_gate_highest_tests;
