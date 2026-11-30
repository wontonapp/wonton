//! 开关 `lan_webui`（ADR-0023）：能冒充主人或者抢先注册的局域网端口默认不开，主人看过风险后打开；改开关时重建开端口的
//! 容器。别的局域网端口不受影响。
//!
//! 用例按被测行为分在 `lan_webui/` 子模块，夹具都在 [`common`]。

use axum::Router;
use axum::routing::get;
use serde_json::Value;
use wonton_protocol::{LanPort, LanProtocol};

use super::super::fake_docker::FakeDocker;
use super::super::lan::webui::{open_ports, switched};
use super::super::languages::Languages;
use super::super::names::container_name;
use super::super::{PluginId, PluginManager, PluginPackage, PluginStatus};
use super::egress::serve;
use super::lan::{binding, created, granted, office, on};
use super::lan_announce::on_announced;
use super::{env_of_container, langs, package};

mod client;
mod closed;
mod common;
pub(crate) use common::*;
mod declaration;
mod errors;
mod open;
