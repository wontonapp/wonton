//! 文件接口的行为测试：进程内调用网关，设备身份放进请求扩展，和隧道入口一样。真的隧道见 `tests/tusd.rs`。
//!
//! 各行为分在同名子模块，共用的网关、设备和回复夹具留在 `common`。

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use http_body_util::BodyExt;
use hyper::header::{self, HeaderMap};
use hyper::{Method, Request, StatusCode};
use iroh::SecretKey;
use serde_json::{Value, json};
use tower::ServiceExt;
use wonton_protocol::{FileId, FileInfo, FileSource};

use super::fakes::loopback_tunnel;
use super::files_plugin_tests::{plugin_origin, plugin_service};
use super::tests::{CORE, TOKEN, owner};
use super::{Gateway, TunnelPeer, router};
use crate::config::PublicUrls;
use crate::files::record::{Accessor, Origin};
use crate::files::test_support::Fixture;
use crate::files::test_support::any_langs;
use crate::http::HttpClient;
use crate::owner::OwnerStore;
use crate::plugin::PluginManager;
use crate::plugin::docker::Engine;
use crate::plugin::image_worker::ImageWorker;
use crate::plugin::lifecycle::LifecycleConfig;
use crate::plugin::store::Store;
use crate::tunnel::Tunnel;

#[path = "files_tests/access.rs"]
mod access;
#[path = "files_tests/audit.rs"]
mod audit;
#[path = "files_tests/common.rs"]
mod common;
#[path = "files_tests/delete.rs"]
mod delete;
#[path = "files_tests/download.rs"]
mod download;
#[path = "files_tests/errors.rs"]
mod errors;
#[path = "files_tests/grants.rs"]
mod grants;
#[path = "files_tests/metadata.rs"]
mod metadata;
#[path = "files_tests/send_to_devices.rs"]
mod send_to_devices;
#[path = "files_tests/thumbnails.rs"]
mod thumbnails;

pub(crate) use common::{Home, Reply, content, home, home_at, home_with, info, paired_gateway};
