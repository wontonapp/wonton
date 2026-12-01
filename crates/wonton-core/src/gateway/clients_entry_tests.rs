//! 客户端入口（8484 上的插件主机名）的行为测试：假插件后端用 axum，原样记录收到的请求，
//! 断言转发过去的请求头和到不了后端的拒绝，不检查路由源码。
//!
//! 各行为分在同名子模块，共用的插件清单、假后端和请求夹具放在 `common`。

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request};
use axum::response::Response;
use hyper::header;
use hyper::{Method, StatusCode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tower::ServiceExt;

use super::fakes::{bind, serve};
use super::tests::{Harness, Reply, owner};
use super::{Gateway, entry_router};
use crate::clients::domain::Domain;
use crate::entry_containers::EntryContainers;
use crate::http::HttpClient;
use crate::matrix::Matrix;
use crate::owner::OwnerStore;
use crate::plugin::fake_docker::FakeDocker;
use crate::plugin::languages::Languages;
use crate::plugin::names::Instance;
use crate::plugin::proxy_auth::ProxyAuth;
use crate::plugin::{PluginManager, PluginPackage, PluginStatus};
use crate::tunnel::Tunnel;
use wonton_tunnel::relays::RelayTable;

use common::*;

mod apps;
mod backend;
mod clients_entry_admission_tests;
mod clients_entry_credentials_tests;
mod clients_entry_forwarding_tests;
mod clients_entry_headers_tests;
mod clients_entry_isolation_tests;
mod clients_entry_policy_tests;
mod clients_entry_proxy_auth_tests;
mod clients_entry_setup_tests;
mod common;
mod gateway;
mod home;
mod race;
mod race_close;
mod race_labels;
mod race_pending;
mod race_target;
mod single;
mod single_host;
mod single_rebuild;

#[path = "clients_guest_entry_tests.rs"]
mod clients_guest_entry_tests;
