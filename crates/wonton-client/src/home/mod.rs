//! 和家里服务器的连接：本机设备身份、iroh 隧道客户端，以及 WebView 和 HTTP 客户端用的本地代理
//! （ADR-0004）。
//!
//! 状态放在 watch 通道里，壳经订阅拿到 [`HomeViewModel`]。网络操作都在核心自己的 tokio 运行时里执行，
//! `dispatch` 不阻塞。

mod background;
mod bind;
mod check;
mod connect;
mod connection;
mod convert;
mod establish;
mod events;
mod failure;
mod invite;
mod link;
mod pairing;
mod pairing_code;
pub(crate) mod path_settings;
mod publish;
mod quality;
mod rebuild;
mod refresh;
mod relays;
mod state;
mod storage;
mod ticket;

#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
use std::sync::atomic::Ordering;
#[cfg(test)]
use std::time::{Duration, Instant};

#[cfg(test)]
use iroh::TransportAddr;
#[cfg(test)]
use tokio::sync::watch;
#[cfg(doc)]
use wonton_protocol::HomeViewModel;
#[cfg(test)]
use wonton_protocol::{CoreError, HomeFailure, HomeStatus, PushMethod};
#[cfg(test)]
use wonton_tunnel::{PathInfo, PathKind};

#[cfg(test)]
use self::convert::path_view;
use self::convert::relay_check;
use self::publish::Published;
pub(crate) use self::state::HomeLink;
pub(crate) use self::storage::{Storage, write_private};
use self::ticket::Ticket;

/// iroh 的网络配置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    /// 中继表从连接信息来（ADR-0048），地址发现照常；连接信息里一个中继都没有时用内置 n0。
    Internet,
    /// 只按连接信息里的直连地址连，不连中继、不做地址发现：本机和局域网测试用。
    DirectOnly,
    /// 只给本机行为测试：按 ticket 连自签测试中继，不做外网地址发现。
    #[cfg(feature = "test-hooks")]
    TestRelay,
}

#[cfg(test)]
mod tests;
