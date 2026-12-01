//! 推送的网关行为：登记只认隧道身份，推送代理只给 Matrix 服务器，吊销设备时推送登记一并作废。推送服务的替身和
//! 解密见 `crate::push` 的测试；这里只看网关。
//!
//! 各行为分在同名子模块，共用的替身和家留在 `common`。

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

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
use super::tests::{CORE, TOKEN, owner};
use super::{Gateway, TunnelPeer, router};
use crate::config::PublicUrls;
use crate::http::HttpClient;
use crate::matrix::Matrix;
use crate::owner::OwnerStore;
use crate::plugin::{PluginId, PluginManager};
use wonton_protocol::BotKeeper;

use crate::plugin::docker::Engine;
use crate::plugin::image_worker::ImageWorker;
use crate::plugin::lifecycle::LifecycleConfig;
use crate::plugin::store::Store;
use crate::push::Push;
use crate::tunnel::Tunnel;

mod common;
mod proxy;
mod pushers;
mod registration;
