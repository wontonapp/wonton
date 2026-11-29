//! 媒体接口的行为测试（ADR-0113 第 2 节“字节路径”）：进程内调网关，设备身份放进请求扩展；提供方是本机
//! 的假 HTTP 服务，按契约记偏移、回 206。
//!
//! 各行为分在同名子模块，共用的假提供方和夹具在 `common`。

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use hyper::{Method, Request};
use serde_json::{Value, json};
use wonton_protocol::media::api::{
    session_item_stream_path, session_stream_path, task_item_content_path, task_upload_path,
};
use wonton_protocol::media::{
    MediaKind, MediaOperation, PlaybackSessionId, ProviderStream, WONTON_DEVICE_HEADER,
    uploads::UPLOAD_OFFSET_HEADER,
};

use super::files_tests::paired_gateway;
use super::tests::CORE;
use super::{Gateway, TunnelPeer, router};
use crate::media::Media;
use crate::media::provider::Candidate;
use crate::media::test_support::{FakeDirectory, Seen, Served, candidate, caps, serve};

#[path = "media_tests/access.rs"]
mod access;
#[path = "media_tests/common.rs"]
mod common;
#[path = "media_tests/download.rs"]
mod download;
#[path = "media_tests/queue.rs"]
mod queue;
#[path = "media_tests/stream.rs"]
mod stream;
#[path = "media_tests/upload.rs"]
mod upload;

pub(in crate::gateway) use common::*;
