//! 活动接口走真实的网关与隧道，安装和身份服务用既有 Docker、Matrix 测试替身。
//!
//! 各行为分在同名子模块，共用的替身和家留在 `common`。

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use http_body_util::BodyExt;
use hyper::{StatusCode, header};
use iroh::SecretKey;
use serde_json::json;
use tower::ServiceExt;
use wonton_protocol::{
    Answer, BOT_ACTIVITY_PATH, BOT_ACTIVITY_WAIT_SECS, BotActivityReport, BotProfileUpdate,
};

use super::fakes::loopback_tunnel;
use super::tests::{CORE, TOKEN, owner};
use super::tunnel_tests::Phone;
use super::{CORE_COOKIE, Gateway, Person, TunnelPeer, router};
use crate::config::PublicUrls;
use crate::http::HttpClient;
use crate::matrix::{Matrix, fake};
use crate::mcp::test_support::Cards;
use crate::mcp::{Bus, Confirmations};
use crate::owner::OwnerStore;
use crate::plugin::fake_docker::FakeDocker;
use crate::plugin::image_worker::ImageWorker;
use crate::plugin::languages::Languages;
use crate::plugin::lifecycle::LifecycleConfig;
use crate::plugin::store::Store;
use crate::plugin::{Permission, PluginId, PluginManager, PluginPackage, PluginStatus};
use crate::tunnel::{Tunnel, TunnelEntry};

use common::*;

mod access;
mod common;
mod errors;
mod family;
mod long_poll;
mod profile;
mod snapshots;
mod tunnel;
mod waiting;
