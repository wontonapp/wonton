//! 私有 home：主人和家人各有挂载，读写随角色，创建中断后用预留账号续上，卸载时处置数据。
//!
//! 用例按被测行为分在 `private_home/` 子模块，夹具都在 [`common`]。

use std::sync::Arc;

use serde_json::Value;
use wonton_protocol::{AiLevel, BotKeeper, MemberStatus, RoleDraft};

use super::super::fake_docker::FakeDocker;
use super::super::manager::PluginManager;
use super::super::manifest::{Permission, PluginId};
use super::super::package::PluginPackage;
use super::super::render::{dry_run_context, render};
use super::langs;
use super::manager::manager_in_container;
use crate::members::{MemberRecord, Members};
use crate::roles::Roles;

#[path = "private_home/common.rs"]
mod common;
pub(crate) use common::*;

/// 每人一个独立的 home，读写随角色，清单权限兜底。
#[path = "private_home/owners.rs"]
mod owners;
/// 渲染期的 home 目标校验和多 Bot 的挂载。
#[path = "private_home/render.rs"]
mod render;

/// 创建中断后接着用预留的账号和房间。
#[path = "private_home/provisioning.rs"]
mod provisioning;
/// 卸载：留下数据、只删自己的卷、重装复用。
#[path = "private_home/removal.rs"]
mod removal;
