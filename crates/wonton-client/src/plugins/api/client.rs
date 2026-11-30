//! 走本地代理的插件管理请求：地址、超时、发送与解析，传输失败统一成“连不上”。
//!
//! 入口是 [`CoreApi`]，都留在它上面；按响应形状分给子模块：`request` 是常驻的读写包装，
//! `detailed` 把错误交给调用方自己分，`upgrade`、`window`、`image` 各管一个接口。

use std::time::Duration;

use reqwest::header::{ACCEPT_LANGUAGE, CONTENT_TYPE};
use reqwest::{Client, Method};
use serde::de::DeserializeOwned;
use url::Url;
use wonton_l10n::l10n;
use wonton_protocol::{
    CoreUpgradeFailure, CoreUpgradeProblem, CoreUpgradeStatus, PluginFailure, PluginImage,
    PluginProblem, minimum_server_version, window_path,
};

use super::ServerVersion;
use super::error::core_error;
use super::response::{CoreApiError, http_error, upgrade_error};
use crate::chat::proxy_url;
use crate::l10n::{CATALOG, language};

mod connect;
mod detailed;
mod exchange;
mod failure;
mod image;
mod request;
mod upgrade;
mod window;

pub(crate) use connect::proxied_client;
pub(crate) use failure::{not_connected, not_paired};

/// 列表、详情、图片：只读家里服务器上已有的东西。隧道卡住时按“连不上”失败，不一直转圈。
pub(crate) const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// 家里的服务器要去来源（GitHub）取东西：商店、商店里的详情、预览，以及引导要取的官方索引和图标。
pub(crate) const SOURCE_TIMEOUT: Duration = Duration::from_secs(120);
/// 安装和升级：响应要等拉完镜像、通过健康检查。Hermes 的镜像约 1 GB，慢的网络要很久；超时后核心照样做完，
/// 结果从已安装列表里看。核心等健康至多 60 分钟（按插件的 healthcheck.start_period 放宽），再留出拉镜像的时间。
pub(in crate::plugins) const INSTALL_TIMEOUT: Duration = Duration::from_secs(90 * 60);

/// 一次请求要用的连接信息：核心的地址、本地代理，以及主人的语言。
#[derive(Clone)]
pub(crate) struct CoreApi {
    pub(in crate::plugins) base: Url,
    pub(in crate::plugins) client: Client,
    pub(in crate::plugins) languages: String,
    /// 这台服务器报过的版本。只有接口回 404 时才去取一次，取不到就不判旧。
    pub(in crate::plugins) version: ServerVersion,
}
