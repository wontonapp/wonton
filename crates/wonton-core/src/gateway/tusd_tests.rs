//! 真的 tusd、真的隧道：确认 ADR-0020 里 tusd 接得上的几点。tusd 用部署时的镜像和参数，开在主机网络上（只有 Linux 上
//! 才连得回测试进程），所以只在 Linux 上编译。
//!
//! 各行为分在同名子模块，共用的容器、现场和回复夹具留在 `common`。

#![cfg(target_os = "linux")]

use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use axum::body::{Body, Bytes};
use futures_util::stream;
use http_body_util::BodyExt;
use hyper::{Method, Response, StatusCode};
use iroh::SecretKey;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use wonton_protocol::FileId;

use super::files_tests::{Home, home_at, home_with};
use super::files_upload_tests::deployed_tusd;
use super::tests::CORE;
use super::tunnel_tests::Phone;
use crate::config::FILE_HOOKS_HOST;
use crate::files::test_support::Fixture;
use crate::http::HttpClient;
use crate::test_docker::Names;
use crate::tunnel::TunnelEntry;

mod common;
mod port_taken;
mod refusals;
mod streaming;
mod unavailable;

pub(in crate::gateway) use common::*;
