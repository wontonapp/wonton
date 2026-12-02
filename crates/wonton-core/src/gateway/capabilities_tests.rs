//! 走真实 TCP 入口，能力授权仍由 PluginManager 的实际声明、连接和服务状态检查决定。
//!
//! 各行为分在同名子模块，共用的替身和夹具留在 `common`。

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use http_body_util::BodyExt;
use hyper::{Method, StatusCode, header};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, oneshot};

use super::ERROR_HEADER;
use super::tests::Harness;
use crate::plugin::languages::Languages;
use crate::plugin::upstreams::Endpoint;
use crate::plugin::{PluginId, PluginPackage, PluginStatus};

use common::*;

mod admission;
mod bot_headers;
mod common;
mod corrupt_bot;
mod streaming;
mod websocket;
