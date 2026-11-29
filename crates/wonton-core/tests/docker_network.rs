//! 核心接入、退出插件网络时，经发布端口连进核心的连接不断（#90）。要真的 Docker Engine：默认网关和发布端口
//! 落在哪个端点，是 Engine 的行为。
//!
//! 用一个回显的容器扮演核心：它在“核心的网络”上发布端口，再像装、卸能出网的插件时那样接入、退出一个名字排在
//! 前面的普通桥接网络。用例按被测行为分在子模块里，夹具都在 [`common`]。

use std::collections::HashMap;
use std::time::Duration;

use bollard::errors::Error as BollardError;
use bollard::models::{
    ContainerCreateBody, HostConfig, Ipam, IpamConfig, NetworkCreateRequest, NetworkInspect,
    PortBinding,
};
use futures_util::{FutureExt, future::join_all};
use ipnet::Ipv4Net;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use wonton_core::plugin::core_address::{Endpoint, last_usable};
use wonton_core::plugin::docker::{Engine, NetworkReach};
use wonton_core::plugin::lan::detect::Detector;
use wonton_core::plugin::network_pool::NetworkPool;

// 共用的真实 Docker 测试辅助：每次运行唯一的实例名和资源回收。
#[path = "../src/test_docker.rs"]
mod test_docker;

#[path = "docker_network/common.rs"]
mod common;
pub(crate) use common::*;

#[path = "docker_network/core_address.rs"]
mod core_address;
#[path = "docker_network/forwarding.rs"]
mod forwarding;
#[path = "docker_network/pool_claim.rs"]
mod pool_claim;
#[path = "docker_network/published_ports.rs"]
mod published_ports;
#[path = "docker_network/subnet_selection.rs"]
mod subnet_selection;
