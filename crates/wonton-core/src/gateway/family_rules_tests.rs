//! 家人网关规则的行为测试（ADR-0045 的“网关管房间规则”“频率和跳数”）：公开房间不放行、Bot 发消息的频率。
//! 跳数在 `hop_limit_tests`，共用这里的 [`Home`]。网关后面接假的 Tuwunel（`crate::matrix::fake`），时钟是注入的，
//! 不许 sleep。
//!
//! 各行为分在同名子模块，共用的网关夹具在 `common`。

use std::collections::BTreeSet;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use wonton_protocol::{BotKeeper, GatewayRefusal};

use crate::plugin::PluginId;
use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use http_body_util::BodyExt;
use hyper::header::{self, HeaderMap};
use hyper::{Method, StatusCode};
use iroh::{EndpointId, SecretKey};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::fakes::loopback_tunnel;
use super::send_limits::{Clock, SendLimiter, SendLimits};
use super::tests::{CORE, TOKEN, owner};
use super::{Gateway, TunnelPeer, router};
use crate::config::{Config, PublicUrls};
use crate::http::HttpClient;
use crate::matrix::Matrix;
use crate::matrix::fake::Room;
use crate::mcp::audit::Audit;
use crate::mcp::test_support::Cards;
use crate::mcp::{Bus, Confirmations};
use crate::owner::OwnerStore;
use crate::plugin::docker::Engine;
use crate::plugin::image_worker::ImageWorker;
use crate::plugin::lifecycle::LifecycleConfig;
use crate::plugin::store::Store;
use crate::plugin::{Permission, PluginManager};
use crate::tunnel::Tunnel;
use std::time::Duration;

#[path = "family_rules_tests/body.rs"]
mod body;
#[path = "family_rules_tests/common.rs"]
mod common;
#[path = "family_rules_tests/config.rs"]
mod config;
#[path = "family_rules_tests/join_rules.rs"]
mod join_rules;
#[path = "family_rules_tests/rate_limit.rs"]
mod rate_limit;
#[path = "family_rules_tests/room_creation.rs"]
mod room_creation;

pub(in crate::gateway) use common::*;
