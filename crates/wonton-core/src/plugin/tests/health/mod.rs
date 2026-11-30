//! 一次性服务和健康状态：安装和核心重启后核对时，一次性服务“已退出、退出码 0”是正常状态；没有健康检查的
//! 服务只能说在运行，不能说健康。

mod common;
use common::*;
mod dependencies;
mod failure_log;
mod one_shot;
mod probe_output;
mod waiting;

use std::time::Duration;

use serde_json::{Value, json};

use crate::l10n::CATALOG;
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::super::compose::DependCondition;
use super::super::fake_docker::FakeDocker;
use super::super::health::{Readiness, Target, wait_for};
use super::super::health_gate::Wait;
use super::super::names::container_name;
use super::super::render::{RenderError, dry_run};
use super::super::{Health, PluginPackage, PluginStatus, PluginView};
use super::manager::manager_with;
use crate::plugin::languages::Languages;

use super::*;
