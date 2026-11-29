use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use crate::gateway::people_limits::PeopleLimits;
use crate::gateway::send_limits::SendLimits;
use crate::plugin::egress::address::ProxyAddress;
use crate::plugin::lan::announce::Announced;
use crate::plugin::names::Instance;
use crate::plugin::network_pool::NetworkPool;
use crate::plugin::storefront::StoreConfig;
use crate::relay_settings::OwnerLayer;
use url::Url;
use wonton_tunnel::relays::RelayTable;

use super::hosts::PublicUrls;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("缺少环境变量 {0}")]
    Missing(&'static str),
    #[error("环境变量 {name} 不合法：{message}")]
    Invalid { name: &'static str, message: String },
}

/// 身份提供方（Ory Hydra）的内部地址：只有核心能访问，插件和浏览器都经网关。两个地址都已规范化成
/// `http://主机:端口`（见 [`http_authority`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OidcProviderConfig {
    pub admin_url: String,
    pub public_url: String,
}

/// Matrix 服务器（Tuwunel）：核心签发登录 JWT、持有管理账号（ADR-0009）。只有核心能直接访问它，设备和 Bot
/// 都经网关。
#[derive(Clone, PartialEq, Eq)]
pub struct MatrixConfig {
    /// 客户端接口的内部地址，已规范化成 `http://主机:端口`。
    pub url: String,
    /// Tuwunel 的 `server_name`。正式安装从 `wonton-core init` 记下的文件读（`WONTON_MATRIX_SERVER_NAME_FILE`）；
    /// 都没设时是基础域名，只给开发环境用。
    pub server_name: String,
    /// 签发登录 JWT 的 Ed25519 私钥（PEM）。Tuwunel 只配对应的公钥。
    pub jwt_key: String,
    /// Tuwunel 的 `registration_shared_secret`：核心用它注册自己的管理账号。
    pub registration_secret: String,
}

impl std::fmt::Debug for MatrixConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatrixConfig")
            .field("url", &self.url)
            .field("server_name", &self.server_name)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    /// 数据根目录。核心在容器里运行时，必须以相同路径挂载进核心容器，
    /// 因为插件的绑定挂载由宿主上的 Docker 解析。
    pub data_dir: PathBuf,
    /// 宿主网络中继的 unix 套接字放哪：默认 `/run/wonton/relay`，路径短、不随数据目录变长（`WONTON_RELAY_DIR`）。
    /// 核心在容器里运行时必须以相同路径挂载进核心容器。
    pub relay_dir: PathBuf,
    pub listen: SocketAddr,
    pub public: PublicUrls,
    /// 核心自己的容器名。设置后核心会加入每个插件网络，用服务的稳定域名（`服务名.<slug>.wonton.internal`）
    /// 访问插件；未设置时（核心直接跑在宿主上）按容器 IP 访问插件。
    pub core_container: Option<String>,
    /// 宿主的 `/dev` 在核心里的路径（`WONTON_HOST_DEV`），用来检测显卡设备和它们所属的组：核心在容器里时由
    /// compose 只读挂载进来；直接跑在宿主上时就是 `/dev`。在容器里却没设时为 `None`，申请显卡的插件装不上，
    /// 原因写明。
    pub host_dev: Option<PathBuf>,
    /// 宿主的 `/run/udev` 在核心里的路径（`WONTON_HOST_UDEV`）：给设备插件挂上 udev 数据库用。宿主没有 udev 时为空。
    pub host_udev: Option<PathBuf>,
    /// 局域网端口只开在这些地址上，不再自动选（`WONTON_LAN_ADDRESSES`，ADR-0019）。必须都是私有地址。
    pub lan_addresses: Option<Vec<IpAddr>>,
    /// 启动器声明的宣告地址（`WONTON_ANNOUNCE_ADDRESSES`，ADR-0019）：设了就不再自动选，端口绑通配地址、告诉手机用它。
    /// 每项是私有地址，可以带前缀（直连网段用）。
    pub announce_addresses: Option<Vec<Announced>>,
    /// 第三方客户端的局域网入口在宿主上发布的端口（`WONTON_CLIENT_PORT`，ADR-0021），默认 8483。
    pub client_port: std::num::NonZeroU16,
    /// 出网插件走的代理（`WONTON_EGRESS_PROXY`，ADR-0023）。设了就只用它，App 里不能改。
    pub egress_proxy: Option<ProxyAddress>,
    /// 安装脚本检测到的代理（`WONTON_EGRESS_PROXY_DETECTED`）：只作初值，App 里能改。
    pub egress_proxy_detected: Option<ProxyAddress>,
    /// 配了出网代理时，链接预览经代理用 DoH 解析域名问的服务器（`WONTON_DOH_URL`，ADR-0065）。不设时用默认的。
    pub doh_url: Option<Url>,
    /// 插件容器的 Docker `CgroupParent`（`WONTON_PLUGIN_SLICE`）；空值不设置。
    pub plugin_slice: Option<String>,
    pub plugin_network_pool: NetworkPool,
    /// 几套核心共用一台 Docker 时（插件开发环境）各自的实例名（`WONTON_INSTANCE`），正式安装不设。
    pub instance: Instance,
    pub oidc: Option<OidcProviderConfig>,
    pub matrix: Option<MatrixConfig>,
    /// tusd 的 `host:port`（`WONTON_TUSD_URL`）：设备上传转发到这里，文件钩子只接受这个地址（ADR-0020）。
    pub tusd: Option<String>,
    /// Mailpit 的内部 API 地址（`WONTON_MAILPIT_URL`），认证密码由核心私有密钥库生成。
    pub mailpit: Option<String>,
    /// 安装器预装的系统插件包所在的目录，每个子目录一个插件包（`WONTON_SYSTEM_PLUGINS`）。
    pub system_plugins: Option<PathBuf>,
    /// 随核心附带的默认插件（如默认 Agent）所在的目录，格式同系统插件的目录，只自动装一次
    /// （`WONTON_DEFAULT_PLUGINS`）。
    pub default_plugins: Option<PathBuf>,
    /// 镜像里那份帮助文档的目录（`WONTON_DOCS`，ADR-0034）。
    pub docs: PathBuf,
    /// 商店：本地的官方索引目录（`WONTON_STORE_INDEX`），列不列社区插件（`WONTON_STORE_COMMUNITY=off` 时不列）。
    pub store: StoreConfig,
    /// 确认卡片发出后多久没回答就过期（`WONTON_CONFIRMATION_TTL_SECS`，ADR-0016）。
    pub confirmation_ttl: Duration,
    /// 卡片上放行时段的长度（`WONTON_CONFIRMATION_WINDOW_SECS`，ADR-0024）。
    pub confirmation_window: Duration,
    /// 网关管 Bot 发消息的数字（ADR-0045），由 `WONTON_BOT_MSG_*` 环境变量改，见 [`SendLimits`] 的字段。
    pub send_limits: SendLimits,
    /// 本机每个人发邀请、发消息的每分钟上限（ADR-0051），由 `WONTON_PEOPLE_*` 环境变量改。
    pub people_limits: PeopleLimits,
    pub tz: String,
    pub puid: u32,
    pub pgid: u32,
    /// 主人的用户名。要等 [`Self::lock_owner`] 对过数据目录里的记录才算数。
    pub username: String,
    /// `WONTON_OWNER_NAME` 的值。
    pub owner_name: Option<String>,
    pub install_timeout: Duration,
    /// 隧道入口（iroh）的 UDP 端口，IPv4 和 IPv6 同端口；0 表示由系统分配。
    pub tunnel_port: u16,
    /// 主人配置的中继表（`WONTON_RELAYS`，ADR-0048）。设了它设置页只读。
    pub relays: Option<OwnerLayer>,
    /// 编译进核心的内置中继（`WONTON_BUILTIN_RELAYS`，构建参数）。
    pub builtin_relays: RelayTable,
    /// 签名的中继列表地址和验签公钥（`WONTON_RELAY_LIST_URL`、`WONTON_RELAY_LIST_PUBKEY`）。
    pub relay_list_url: Option<String>,
    pub relay_list_pubkey: Option<String>,
    /// 主人自己的中继表文件（`WONTON_RELAYS_FILE`）。不设时是数据目录里的 `core/relays.json`，
    /// `none` 表示不用文件；`WONTON_RELAYS` 设了时文件被忽略。
    pub relay_settings_file: Option<PathBuf>,
    /// 推送代理的专用监听（`WONTON_PUSH_LISTEN`），不设就不开；主机名在启动时解析。
    pub push_listen: Option<String>,
    /// 我们的推送中继要求的 VAPID 私钥（`WONTON_PUSH_VAPID_KEY` 或 `WONTON_PUSH_VAPID_KEY_FILE`，
    /// 不带填充的 base64url 标量）。和 `push_vapid_subject` 一起设才生效。
    pub push_vapid_key: Option<String>,
    /// VAPID 的 `sub`（`WONTON_PUSH_VAPID_SUBJECT`），`mailto:` 或 `https:`。
    pub push_vapid_subject: Option<String>,
    /// `matrix_rtc` 提供方网络里服务器名别名的 TLS 监听（`WONTON_MATRIX_RTC_LISTEN`，ADR-0096），不设就不开。
    /// 授权服务按 Matrix 的服务器发现连 443，正式安装写 `0.0.0.0:443`：核心在容器里，只经插件网络到达。
    pub matrix_rtc_listen: Option<String>,
    /// 联邦出站代理监听的 `主机:端口`（`WONTON_FEDERATION_LISTEN`，ADR-0050），主机名在启动时解析。
    /// 正式安装写的是核心在内部网络上的别名：只绑在那个网络的地址上，插件网络里连不到。
    pub federation_listen: String,
    /// Tuwunel 的联邦端口（`WONTON_MATRIX_FEDERATION_ADDR`，ADR-0050），主机名用时解析。
    pub matrix_federation_addr: String,
    /// 配对联邦的证书材料目录（`WONTON_PEER_TLS_DIR`，ADR-0112）：本机 CA 的证书和私钥。
    /// 不设时出站不终结 TLS（还没装过证书材料）。
    pub peer_tls_dir: Option<PathBuf>,
    /// 升级时看的渠道（`WONTON_CORE_SOURCE`）：`仓库:tag`。正式安装才有（ADR-0025）。
    pub core_source: Option<String>,
    /// compose 文件和 `.env` 所在的目录（`WONTON_INSTALL_DIR`）。正式安装才有。
    pub install_dir: Option<PathBuf>,
}

pub(super) fn invalid(name: &'static str, message: &str) -> ConfigError {
    ConfigError::Invalid {
        name,
        message: message.to_owned(),
    }
}
