//! 局域网端口（`network.lan`，ADR-0019）：端口只发布在选出的地址上；不能出网的插件另接一个关掉伪装的网络；
//! 地址变了只重建开端口或插值用到地址的容器；选不出地址时装不上、已装的标为异常，地址回来后恢复。

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use wonton_protocol::{LanChoice, LanFailure, LanInterfaceKind};

use super::super::fake_docker::FakeDocker;
use super::super::lan::{Detector, Lan};
use super::super::languages::Languages;
use super::super::package::PackageError;
use super::super::render::dry_run;
use super::super::{PluginId, PluginPackage, PluginStatus};
use super::manager::{manager_in_container, manager_with};
use super::{env_of_container, langs, message, package};

mod common;
pub(super) use common::*;

#[path = "lan/address_change.rs"]
mod address_change;
#[path = "lan/degrade.rs"]
mod degrade;
#[path = "lan/manifest.rs"]
mod manifest;
#[path = "lan/preview.rs"]
mod preview;
#[path = "lan/probe.rs"]
mod probe;
#[path = "lan/publish.rs"]
mod publish;
#[path = "lan/settings.rs"]
mod settings;
