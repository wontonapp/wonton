//! Interrupted Docker creates must not strand a previously installed plugin in Created.
//!
//! 用例按被测行为分在 `rebuild_resume/` 子模块，夹具都在 [`common`]。

use std::sync::Arc;
use std::time::Duration;

use bollard::models::ContainerCreateBody;
use wonton_protocol::{PluginDesiredState, PluginRecovery, PluginRecoveryStage};

use super::super::docker::EngineError;
use super::super::fake_docker::FakeDocker;
use super::super::{PluginManager, PluginStatus};
use super::manager::manager_with;
use super::package;

pub(super) use super::langs;

#[path = "rebuild_resume/common.rs"]
mod common;
pub(crate) use common::*;

/// 失败的重建按 30/60/120/240/300 秒退避，用满五次才停，重启不重置次数。
#[path = "rebuild_resume/budget.rs"]
mod budget;
/// 假 Docker 的提交型创建超时只打一次、只影响各自的实例；停止可观测，启动保留配置的健康状态。
#[path = "rebuild_resume/fake.rs"]
mod fake;
/// 中断的日志和缺失的容器：有恢复阶段就接着换，旧记录里的显式停止不自动拉起来。
#[path = "rebuild_resume/journal.rs"]
mod journal;
/// 换容器只做一次，先交配置、等 one-shot 完成再起服务；Starting 日志不假设配置已交过。
#[path = "rebuild_resume/replacement.rs"]
mod replacement;
/// 提交型创建超时后从留下的 Created 容器续上，重启和容器缺失都不丢数据。
#[path = "rebuild_resume/resume.rs"]
mod resume;
/// 显式停止扛过重启和漂移，直到主人手动启动；失败的停止保留停止意图，旧元数据盖不掉。
#[path = "rebuild_resume/stop.rs"]
mod stop;
