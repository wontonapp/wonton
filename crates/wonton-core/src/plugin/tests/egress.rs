//! 出网：没有声明 `network.egress` 的插件网络是 Docker 的内部网络；核心在容器里时连宿主也隔开。
//!
//! 用例按被测行为分在同名子模块，夹具都在 [`common`]。

use axum::Router;
use axum::routing::get;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::super::egress::{EgressVars, PROXY_URL};
use super::super::fake_docker::FakeDocker;
use super::super::names::container_name;
use super::super::package::PluginPackage;
use super::super::render::{Deployment, InstallContext, dry_run_context, render};
use super::super::store::{InstalledRecord, Store};
use super::super::{PluginId, PluginStatus};
use super::manager::{manager_in_container, manager_with, manager_with_oidc};
use super::package;
use super::{env_of, fake_hydra, langs};

mod common;
mod core_address;
mod gateway;
mod healthcheck;
mod host_services;
mod network;
mod proxy_env;

pub(super) use common::*;
