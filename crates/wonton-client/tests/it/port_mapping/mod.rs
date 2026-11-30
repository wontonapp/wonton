//! 插件端口在本机的同号映射（ADR-0072）：只经导出给原生壳的接口驱动，隧道对面是 `rig` 里的假服务端。

mod background;
mod common;
use common::*;
mod manual;
mod older_server;
mod reach;
mod refusals;
mod rig;
mod taken_port;
mod tunnel_drop;
mod udp;
mod visibility;

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use wonton_client::{HomeStatus, MappedPort, PortMappingState, PortProtocol};
use wonton_tunnel::PortResolveError;

use crate::home::support::bind_udp_until_free;
use crate::plugins::rig::{FakeHome, WAIT, running};
use rig::{App, MapHome, PLUGIN, free_port, remote};
