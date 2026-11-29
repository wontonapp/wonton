//! 上传的行为测试：钩子的鉴权和决定、转发、放文件、清理。tusd 用记下请求头的替身；真的 tusd 见 `tusd_tests`。
//!
//! 各行为分在同名子模块，共用的假 tusd、设备和待完成上传在 `common`。

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request};
use hyper::header::HeaderMap;
use hyper::{Method, StatusCode};
use iroh::SecretKey;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use wonton_protocol::FileId;

use super::TunnelPeer;
use super::files_tests::{Home, Reply, home_with, info};
use crate::config::FILE_HOOKS_HOST;
use crate::files::test_support::any_langs;
use crate::plugin::manager::now_secs;

pub(in crate::gateway) use common::*;
pub(in crate::gateway) use deploy::deployed_tusd;

// 子模块里的 `super::tests::CORE` 落在网关测试的公共主机名上。
pub(in crate::gateway) use super::tests;

#[path = "files_upload_tests/access.rs"]
mod access;
#[path = "files_upload_tests/cancel.rs"]
mod cancel;
#[path = "files_upload_tests/common.rs"]
mod common;
#[path = "files_upload_tests/create.rs"]
mod create;
#[path = "files_upload_tests/deploy.rs"]
mod deploy;
#[path = "files_upload_tests/failure.rs"]
mod failure;
#[path = "files_upload_tests/forwarding.rs"]
mod forwarding;
#[path = "files_upload_tests/hooks.rs"]
mod hooks;
#[path = "files_upload_tests/placing.rs"]
mod placing;
#[path = "files_upload_tests/progress.rs"]
mod progress;
#[path = "files_upload_tests/sweep.rs"]
mod sweep;
#[path = "files_upload_tests/upstream.rs"]
mod upstream;
