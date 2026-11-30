//! 宿主网络的网页和 MCP 服务经 unix 套接字中继（ADR-0036）。
//!
//! 用例按被测行为分在 `host_relay/` 子模块：服务名保留、`/proc` 地址解析、渲染计划、
//! 防火墙提示、安装/看守/卸载和中继目录与套接字路径；夹具都在 [`common`]。

mod common;
mod firewall;
mod lifecycle;
mod names;
mod paths;
mod plan;
mod proc_net;

pub(super) use super::super::fake_docker::FakeDocker;
pub(super) use super::super::host_relay::{
    HostRelay, MAX_SOCKET_PATH, Purpose, container, parse_proc_ip, path_too_long, socket_path,
};
pub(super) use super::super::languages::Languages;
pub(super) use super::super::manager::PluginManager;
pub(super) use super::super::manifest::{Permission, PluginId};
pub(super) use super::super::names::Instance;
pub(super) use super::super::package::{PackageError, PluginPackage};
pub(super) use super::langs;
pub(super) use super::package;
pub(super) use std::fs;
pub(super) use std::os::unix::fs::MetadataExt;
pub(super) use std::path::{Path, PathBuf};
pub(super) use tokio::net::UnixListener;
