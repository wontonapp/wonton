//! 默认路由探测的行为测试：给定网关行为，断言详情页的轻提示和补全请求的次数。
//! 插件状态不因模型问题改变（ADR-0055：状态由容器健康决定）；补全的计费节奏见 `model_health`。

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use serde_json::json;
use tokio::net::TcpListener;
use tokio::time::{Duration, Instant};

use super::super::manifest::Permission;
use super::super::names::container_name;
use super::super::{PluginId, PluginPackage, PluginStatus};
use super::manager::manager_with;
use super::{env_of_container, langs, package};

#[path = "models_route/common.rs"]
mod common;
pub(super) use common::*;

#[path = "models_route/hints.rs"]
mod hints;
#[path = "models_route/preview.rs"]
mod preview;
#[path = "models_route/probes.rs"]
mod probes;
#[path = "models_route/providers.rs"]
mod providers;
#[path = "models_route/settings.rs"]
mod settings;
