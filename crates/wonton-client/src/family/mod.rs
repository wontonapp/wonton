//! 成员页（ADR-0088）：设置里的“成员”。主人和管理员在这里领人进门、批加入请求、移除丢了的手机，
//! 主人还在这里给人换角色。角色页也在这一块：邀请时选的就是它。
//!
//! 状态分三份：成员列表、加入请求和角色，各自的 `loading`/`problem` 分开，一次失败不糊到别处。
//! 成员和请求只有“管理成员”能读，角色只有主人能读；读不到的接口按空列表处理，页面按
//! [`wonton_protocol::FamilyAccess`](wonton_protocol::FamilyAccess) 决定显示哪些操作。
//!
//! 页面开着时每几秒重取一次成员和请求：对方扫码、管理员在别的设备上批了，这里都自己跟上，不用退出重进。
//!
//! 各职责分在同名子模块。

mod actions;
mod api;
mod fetch;
mod follow;
mod link;
mod members;
mod requests;
mod roles;
mod rows;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};

use tokio::runtime::Handle;
use tokio::sync::watch::Sender as WatchSender;

use wonton_protocol::FamilyViewModel;

use crate::home::HomeLink;
use crate::plugins::PluginsLink;

pub(crate) struct FamilyLink {
    runtime: Handle,
    home: Arc<HomeLink>,
    plugins: Arc<PluginsLink>,
    view: WatchSender<FamilyViewModel>,
    /// 页面开着：定时重取。
    live: AtomicBool,
    /// 有跟随时钟在跑；停下时清掉，回到页面再起。
    following: AtomicBool,
    /// 同一时刻只跑一次取数。
    queue: tokio::sync::Mutex<()>,
    /// 每次重取加一，只有最后发起的那次能写进 ViewModel。
    epoch: AtomicU64,
}
