//! “HTTPS 和域名”设置页（ADR-0089 第 2–4 节）：后缀、服务商、凭据、订户协议和证书状态。
//!
//! 表单里输入的凭据由壳当场带走，ViewModel 只给变量名和“存过没有”，取回状态时不带任何凭据原文。

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tokio::runtime::Handle;
use tokio::sync::watch::Sender as WatchSender;
use wonton_protocol::{ClientsDomainViewModel, ProxySettings};

use crate::home::HomeLink;

mod dispatch;
mod fetch;
mod form;
mod helpers;
mod link;
mod save;
mod view;

use form::Selection;

pub(crate) struct ClientsDomainLink {
    handle: Handle,
    home: Arc<HomeLink>,
    view: WatchSender<ClientsDomainViewModel>,
    /// 请求带的 `Accept-Language`，壳用 `SetLanguages` 告诉核心。
    languages: Mutex<Vec<String>>,
    /// 本地代理的凭据和端口随每次建连换；同一个代理上复用连接。
    client: Mutex<Option<(ProxySettings, reqwest::Client)>>,
    /// 同一时刻只跑一次请求；保存成功后的刷新排在正在跑的后面。
    queue: tokio::sync::Mutex<()>,
    /// 服务器上现在存着的服务商代码：重试时沿用，“其他”时也有。
    saved_provider: Mutex<Option<String>>,
    /// 取到过一份设置：换了语言要重新取，“详情”是核心按 App 的语言写的。
    fetched: AtomicBool,
    /// 上一次取回的服务商和域名（服务器上现在存的值）；表单与它不同就还在草稿里。
    served: Mutex<Option<(Option<String>, Selection)>>,
}
