//! 夹具：测试进程里的核心、用正式 compose 起一套 Tuwunel 安装、发消息和等送达。

mod core;
mod diagnose;
mod docker;
mod retry;
mod stack;
mod timeline;

pub(crate) use core::Core;
pub(crate) use diagnose::diagnose;
pub(crate) use retry::until;
pub(crate) use stack::Stack;
pub(crate) use timeline::{received, send_text};

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iroh::{EndpointAddr, EndpointId};

// 共享 CI 主机和 194 一样慢：中继 online、单次 HTTP 都给足时间，别把慢当失败。
pub(crate) const WAIT: Duration = Duration::from_secs(60);

/// Tuwunel 要连回测试进程里的转发组件。Linux 上宿主的防火墙（比如 ufw）常常挡住容器到宿主的连接（CI 的
/// runner 上实测），回环地址不受影响，所以 Tuwunel 用宿主的网络、只听回环地址，端口由它自己挑（同
/// wonton-matrix 的 testkit）。别处（Docker Desktop、OrbStack）两套各在自己的 Docker 网络上，经
/// `host.docker.internal` 到宿主。
pub(crate) const HOST_NETWORK: bool = cfg!(target_os = "linux");

/// 服务器名 → 对方的 endpoint ID 和地址，两个转发组件共用（核心按 `core/peers.json` 查的形状）。
pub(crate) type Pairings = Arc<Mutex<BTreeMap<String, (EndpointId, EndpointAddr)>>>;
