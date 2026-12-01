//! 好友页（ADR-0051 b 路）：请求就是 Matrix 的私聊邀请，好友名单由核心存着。
//!
//! 好友关系是 Matrix 事实，但“谁是好友、在哪个组”要跨设备、给网关分享认人，所以名单在核心：
//! 有自家服务器时经 `/_wonton/api/friends` 取和改；外部 Matrix 账号没有服务器，清单放在本机
//! （[`local`]）。邀请、同意、拒绝、取消都直接走 Matrix，核心只在同意之后记下身份。
//!
//! 屏蔽分两种：个人屏蔽写 MSC4155 的 `m.ignored_user_list`（用户或整台服务器，只影响邀请），
//! 整台服务器拉黑写核心的 `forbidden_remote_server_names`，只有主人能做。

mod api;
mod blocking;
mod dispatch;
mod link;
mod list;
mod local;
mod requests;
mod support;
mod sync;

#[cfg(test)]
mod friend_errors_tests;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use tokio::runtime::Handle;
use tokio::sync::watch::Sender as WatchSender;
use url::Url;
use wonton_protocol::{FriendsViewModel, ProxySettings};

use crate::chat::ChatLink;
use crate::home::HomeLink;

pub(crate) struct FriendsLink {
    handle: Handle,
    home: Arc<HomeLink>,
    chat: Arc<ChatLink>,
    dir: PathBuf,
    view: WatchSender<FriendsViewModel>,
    /// 和服务器说话用的本地代理客户端，随代理设置重换。
    client: Mutex<Option<(ProxySettings, reqwest::Client)>>,
    /// 同一时刻只跑一次取列表。
    queue: tokio::sync::Mutex<()>,
    /// 外部账号的本机清单。
    local: Mutex<local::Local>,
    /// 取到过列表：设置首页的入口要显示人数。
    listed: AtomicBool,
    /// 核心名单是不是主人的；家人（与外部账号一样）只留本机清单。
    server_scope: AtomicBool,
}

/// `Url` 在测试里也要用。
pub(crate) fn _base() -> Option<Url> {
    None
}
