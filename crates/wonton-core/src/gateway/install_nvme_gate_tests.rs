//! 要管理员批的 NVMe 安装：两张卡、SATA 一张卡；从发卡到执行之间设备换了就不执行。
//!
//! 各行为分在同名子模块，共用的夹具在 `common`。

use hyper::{Method, StatusCode};
use serde_json::{Value, json};

use super::super::family_tests::{bearer, send_as};
use super::super::tests::{CORE, Harness};
use super::{echo_compose, invite_member};
use crate::plugin::languages::Languages;

#[path = "install_nvme_gate_tests/common.rs"]
mod common;

#[path = "install_nvme_gate_tests/install.rs"]
mod install;

#[path = "install_nvme_gate_tests/upgrade.rs"]
mod upgrade;

#[path = "install_nvme_gate_tests/preview.rs"]
mod preview;

#[path = "install_nvme_gate_tests/device_swap.rs"]
mod device_swap;

pub(crate) use common::*;
