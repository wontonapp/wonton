use super::spec::{Capability, Credentials, HostedForm, HostedMount};
use crate::plugin::manifest::Runtime;

/// 模型网关（ADR-0008）：专用字段照旧在 `provides.models`，使用方写 `wants: [models]`（老清单的
/// `models` 权限继续收）。
pub const MODELS: Capability = Capability {
    name: "models",
    interface: "OpenAI 兼容 API（provides.models.apis），凭据按使用方隔离",
    credentials: Credentials::Required,
    high_privilege: false,
    hosted: None,
};

/// 出网代理（ADR-0039）：没有使用方声明，申请了 `network.egress` 的插件都经它，不能写在 requires/wants 里。
/// 连接确认不适用（没有使用方声明），风险由 `egress.proxy` 高权限在安装时管。
pub const EGRESS_PROXY: Capability = Capability {
    name: "egress_proxy",
    interface: "HTTP 代理：出口设置在提供方（provides.egress_proxy）",
    credentials: Credentials::None,
    high_privilege: false,
    hosted: None,
};

/// 种子下载器：Flood、Prowlarr 这些使用方连它。
pub const TORRENT_CLIENT: Capability = Capability {
    name: "torrent_client",
    interface: "qBittorrent Web API v2（/api/v2/）",
    credentials: Credentials::None,
    high_privilege: false,
    hosted: None,
};

/// 媒体服务器：Seerr 这些使用方连它，凭据是每个使用方一把的 API key。
pub const JELLYFIN: Capability = Capability {
    name: "jellyfin",
    interface: "Jellyfin 的 HTTP API",
    credentials: Credentials::Required,
    high_privilege: false,
    hosted: None,
};

/// 静态网页托管（ADR-0080）：HTTP 静态文件语义，按 `X-Wonton-Plugin` 选子目录。
pub const STATIC_WEB: Capability = Capability {
    name: "static_web",
    interface: "HTTP 静态文件（RFC 9110 的 GET/HEAD、条件请求、Range），站点根是挂载点下的 <X-Wonton-Plugin>/",
    credentials: Credentials::None,
    high_privilege: false,
    hosted: Some(HostedForm {
        runtime: Some(Runtime::StaticWeb),
        package_dir: Some("static_web.root"),
        mount: Some(HostedMount::ReadOnly),
    }),
};

/// 静态网页的数据存储（ADR-0080）：WebDAV 整文件读写的子集。
pub const WEB_STORAGE: Capability = Capability {
    name: "web_storage",
    interface: "WebDAV（RFC 4918）整文件子集：GET/HEAD/PUT/DELETE/MKCOL/PROPFIND（Depth 0、1）加 RFC 9110 条件请求；\
                每个插件 64 MiB、1024 个文件、单文件 8 MiB，超了回 507",
    credentials: Credentials::None,
    high_privilege: false,
    hosted: Some(HostedForm {
        runtime: None,
        package_dir: None,
        mount: Some(HostedMount::ReadWrite),
    }),
};

/// 个人数据（ADR-0098）：手机的位置和健康数据，按人分开存。路径和类型在 `wonton-protocol::personal_data`。
/// 使用方是核心自己的 MCP 工具，凭据仍按使用方签发（ADR-0053 的能力表）。
pub const PERSONAL_DATA: Capability = Capability {
    name: "personal_data",
    interface: "位置和健康数据的存取（POST /location、POST /health、GET /query、DELETE /data、GET /export、\
                 POST /cleanup），每个请求带 X-Wonton-User",
    credentials: Credentials::Required,
    high_privilege: false,
    hosted: None,
};

/// 媒体源（ADR-0113）：列条目、上传、取播放计划，核心是使用方。与 `jellyfin`（Seerr 之类窄用途）并存，
/// 同一个插件可以两样都提供。路径和失败信封在 `wonton-protocol::media`。
pub const MEDIA_SOURCE: Capability = Capability {
    name: wonton_protocol::media::MEDIA_CAPABILITY,
    interface: "媒体源：GET /_wonton/capabilities 自报 operations 与 kinds，条目、上传、播放计划各走 /items、/uploads、/playback；\
                每个请求带 X-Wonton-User，失败回 MediaFailure 信封",
    credentials: Credentials::Required,
    high_privilege: false,
    hosted: None,
};

/// 远端 MCP（ADR-0066 第 3 节）：核心不直接外连，交给提供这个能力的连接器；没有包内目录，提供方不写 `mount`。
pub const REMOTE_MCP: Capability = Capability {
    name: "remote_mcp",
    interface: "MCP Streamable HTTP（2025-11-25）。核心发往提供方的每个请求带 `X-Wonton-Plugin`、\
                `X-Wonton-Remote-Url`、`X-Wonton-Remote-Auth`、`X-Wonton-Remote-Forward`；另有 `/_wonton/probe`、\
                `/_wonton/oauth/start`、`/_wonton/oauth/finish`、`DELETE /_wonton/plugins/{id}`",
    credentials: Credentials::None,
    high_privilege: false,
    hosted: Some(HostedForm {
        runtime: Some(Runtime::RemoteMcp),
        package_dir: None,
        mount: None,
    }),
};

/// MatrixRTC 的 LiveKit 授权服务（ADR-0096）：使用方是任何 MatrixRTC 客户端，经网关 Matrix 对外地址下的
/// [`MATRIX_RTC_PREFIX`] 到达提供方，所以和出网代理一样不能写在 requires/wants 里，同一时间只有一个提供方。
pub const MATRIX_RTC: Capability = Capability {
    name: "matrix_rtc",
    interface: "MSC4195 的 LiveKit 授权服务（/sfu/get、/get_token），用 Matrix OpenID 令牌换 LiveKit 令牌",
    credentials: Credentials::None,
    high_privilege: false,
    hosted: None,
};

/// Tuwunel 公布的 `livekit_url` 在 Matrix 对外地址下的路径，网关去掉它转给 [`MATRIX_RTC`] 的提供方。
pub const MATRIX_RTC_PREFIX: &str = "/_wonton/matrix-rtc";

/// 注入给 [`MATRIX_RTC`] 提供方的 Matrix 服务器名（填 lk-jwt-service 的 `LIVEKIT_FULL_ACCESS_HOMESERVERS`）。
pub const MATRIX_SERVER_NAME_VAR: &str = "WONTON_MATRIX_SERVER_NAME";

/// 没有使用方声明的能力：核心或网关自己用，不能写在 requires/wants 里。
pub fn has_no_consumer(name: &str) -> bool {
    name == EGRESS_PROXY.name || name == MATRIX_RTC.name
}

/// 全部核心定义的能力。加一项要改核心、发版：第三方插件作者不能自己发明不带 `x-` 的能力。
pub const ALL: &[Capability] = &[
    MODELS,
    EGRESS_PROXY,
    TORRENT_CLIENT,
    JELLYFIN,
    STATIC_WEB,
    WEB_STORAGE,
    REMOTE_MCP,
    MATRIX_RTC,
    PERSONAL_DATA,
    MEDIA_SOURCE,
];

pub fn lookup(name: &str) -> Option<&'static Capability> {
    ALL.iter().find(|capability| capability.name == name)
}
