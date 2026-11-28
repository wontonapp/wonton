//! 核心认识的能力表（ADR-0053）：清单的 `requires`/`wants` 和 `provides` 的键只能用表里的名字，
//! 或者按 `x-<作者>.<名字>` 格式自己定义的第三方能力。核心只按名字配对提供方和使用方。
//!
//! 转发约束：使用方经 `<名字>.wonton.internal` 的访问走模型网关同一条转发路径（WebSocket 升级、流式
//! 不缓冲、不限时），不得另起一套。

use super::languages::Languages;
use super::manifest::{Manifest, ManifestError, Runtime};
use super::provides::Provides;
use crate::l10n::text;

/// 一项核心定义的能力：名字加接口约定。
pub struct Capability {
    /// 能力名：小写字母和下划线。清单 `requires`/`wants` 和 `provides` 的键里写的就是它。
    pub name: &'static str,
    /// 接口约定：使用方能期待提供方支持什么。
    pub interface: &'static str,
    /// 提供方要不要声明凭据命令（ADR-0053）。
    pub credentials: Credentials,
    /// 是不是高权限能力（ADR-0053 的“高权限能力”）：使用方连上它要主人确认。第三方能力不在这张表里，
    /// 按提供方算——提供方申请了 ADR-0036 的任一级高权限，或者它是 Agent 插件，就算高权限。
    pub high_privilege: bool,
    /// 托管形态（ADR-0080）：核心不执行，交给提供方。要挂目录的，提供方在 `provides.<名字>.mount`
    /// 写挂载点；不是托管能力的写了 `mount` 不合法。
    pub hosted: Option<HostedForm>,
}

/// 托管能力交给提供方的目录（`<核心数据目录>/hosted/<能力名>/`，每个插件一个子目录）怎么挂。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostedForm {
    /// 能写在清单 `runtime` 里的形态；只能被 `requires`/`wants` 的为空。
    pub runtime: Option<Runtime>,
    /// 包里交给提供方的目录取自哪个清单字段；没有包内目录的为空。
    pub package_dir: Option<&'static str>,
    /// 交给提供方的目录怎么挂；不挂目录的托管形态（提供方只靠清单字段干活）为空，这时提供方不写 `mount`。
    pub mount: Option<HostedMount>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostedMount {
    ReadOnly,
    ReadWrite,
}

/// 提供方要不要声明签发和吊销凭据的命令（ADR-0053）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Credentials {
    /// 不用凭据：提供方只认经核心转发来的请求，声明了反而是错的。
    None,
    /// 可以声明，声明了就给每个使用方注入 `WONTON_<名字>_KEY`。
    Optional,
    /// 必须声明，没有它使用方进不去。
    Required,
}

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

/// 能力名转成注入变量里的名字段：转大写，非字母数字换成 `_`（ADR-0053）。
pub fn variable_stem(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// 注入给使用方的地址变量，如 `WONTON_MODELS_URL`。
pub fn var_url(name: &str) -> String {
    format!("WONTON_{}_URL", variable_stem(name))
}

/// 注入给使用方的凭据变量，如 `WONTON_MODELS_KEY`（提供方声明了 `credentials` 时）。
pub fn var_key(name: &str) -> String {
    format!("WONTON_{}_KEY", variable_stem(name))
}

/// 使用方在插件网络里访问的内部别名，如 `models.wonton.internal`。
pub fn alias(name: &str) -> String {
    format!("{name}.wonton.internal")
}

/// 是不是第三方定义的能力名：`x-<作者>.<名字>`，作者和名字都是小写字母、数字、连字符（ADR-0053）。
pub fn is_third_party(name: &str) -> bool {
    let Some((author, capability)) = name
        .strip_prefix("x-")
        .and_then(|rest| rest.split_once('.'))
    else {
        return false;
    };
    is_label(author) && is_label(capability)
}

fn is_label(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// 能力名要么在表里，要么是合法的第三方名字；带 `x-` 但不合法的单说，别让主人误会要升级核心。
fn check_name(name: &str, langs: &Languages) -> Result<(), ManifestError> {
    if lookup(name).is_some() || is_third_party(name) {
        return Ok(());
    }
    if name.starts_with("x-") {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-capability-third-party-format",
            &[("capability", name.into())],
        )));
    }
    Err(ManifestError::Invalid(text(
        langs,
        "plugin-capability-unknown",
        &[("capability", name.into())],
    )))
}

/// 这个插件是不是声明提供了这项能力。
pub fn is_provided(capability: &Capability, manifest: &Manifest) -> bool {
    let Some(provides) = &manifest.provides else {
        return false;
    };
    let (models, egress_proxy) = (MODELS.name, EGRESS_PROXY.name);
    match capability.name {
        x if x == models => provides.models.is_some(),
        x if x == egress_proxy => provides.egress_proxy.is_some(),
        _ => provides.capabilities.contains_key(capability.name),
    }
}

/// 清单是不是按名字提供了这个能力（含 `models`、`egress_proxy` 的专用字段）。
/// ADR-0061 第 9 节：提供方可以 `requires`/`wants` 自己也提供的能力。
pub fn is_self_provided(manifest: &Manifest, name: &str) -> bool {
    let Some(provides) = &manifest.provides else {
        return false;
    };
    provides.capabilities.contains_key(name)
        || (name == MODELS.name && provides.models.is_some())
        || (name == EGRESS_PROXY.name && provides.egress_proxy.is_some())
}

/// 清单的 `requires`/`wants` 和 `provides` 校验（ADR-0053）。
pub fn validate(manifest: &Manifest, langs: &Languages) -> Result<(), ManifestError> {
    for (field, names) in [("requires", &manifest.requires), ("wants", &manifest.wants)] {
        for name in names {
            check_name(name, langs)?;
            if has_no_consumer(name) {
                return Err(ManifestError::Invalid(text(
                    langs,
                    "plugin-capability-no-consumer",
                    &[("capability", name.as_str().into())],
                )));
            }
        }
        if let Some(duplicate) = first_duplicate(names) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-capability-duplicate",
                &[("field", field.into()), ("capability", duplicate.into())],
            )));
        }
    }
    if let Some(name) = manifest
        .requires
        .iter()
        .find(|name| manifest.wants.contains(name))
    {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-capability-in-both-lists",
            &[("capability", name.as_str().into())],
        )));
    }
    // `models` 只走 `wants`：网关不是安装门槛，提供方自己也提供时同样可以 wants。
    if manifest.requires.iter().any(|name| name == MODELS.name)
        && !is_self_provided(manifest, MODELS.name)
    {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-capability-models-in-requires",
            &[],
        )));
    }
    // ADR-0061 第 9 节：提供方可以 requires 自己也提供的能力（按名字比，不写死某个能力），别的照旧拒。
    for name in &manifest.requires {
        if manifest.provides.is_some() && !is_self_provided(manifest, name) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-capability-provider-requires",
                &[("capability", name.as_str().into())],
            )));
        }
    }
    if let Some(provides) = &manifest.provides {
        validate_provides(provides, langs)?;
    }
    Ok(())
}

fn validate_provides(provides: &Provides, langs: &Languages) -> Result<(), ManifestError> {
    for (name, service) in &provides.capabilities {
        check_name(name, langs)?;
        if service.port == 0 {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-capability-port-zero",
                &[("capability", name.as_str().into())],
            )));
        }
        let hosted = lookup(name)
            .and_then(|capability| capability.hosted)
            .and_then(|hosted| hosted.mount);
        match (&service.mount, hosted) {
            (None, Some(_)) => {
                return Err(ManifestError::Invalid(format!(
                    "provides.{name}.mount 必填：托管能力要声明核心把目录挂到哪里"
                )));
            }
            (Some(_), None) => {
                return Err(ManifestError::Invalid(format!(
                    "provides.{name}.mount 只能写在要挂目录的托管能力上"
                )));
            }
            (Some(mount), Some(_)) => {
                super::manifest_agent::validate_mount(&format!("provides.{name}.mount"), mount)?;
            }
            (None, None) => {}
        }
        let required = matches!(
            lookup(name).map(|capability| capability.credentials),
            Some(Credentials::Required)
        );
        match (&service.credentials, required) {
            (None, true) => {
                return Err(ManifestError::Invalid(text(
                    langs,
                    "plugin-capability-credentials-required",
                    &[("capability", name.as_str().into())],
                )));
            }
            (Some(_), false)
                if lookup(name).is_some_and(|c| c.credentials == Credentials::None) =>
            {
                return Err(ManifestError::Invalid(text(
                    langs,
                    "plugin-capability-credentials-forbidden",
                    &[("capability", name.as_str().into())],
                )));
            }
            _ => {}
        }
        if name == wonton_protocol::media::MEDIA_CAPABILITY {
            for (field, empty) in [
                ("operations", service.operations.is_empty()),
                ("kinds", service.kinds.is_empty()),
            ] {
                if empty {
                    return Err(ManifestError::Invalid(text(
                        langs,
                        "plugin-capability-media-source-empty",
                        &[
                            ("capability", name.as_str().into()),
                            ("field", field.into()),
                        ],
                    )));
                }
            }
        }
        if let Some(credentials) = &service.credentials {
            for (field, argv) in [
                ("issue", &credentials.issue),
                ("revoke", &credentials.revoke),
            ] {
                if !argv
                    .iter()
                    .any(|arg| arg.contains(super::provides::NAME_PLACEHOLDER))
                {
                    return Err(ManifestError::Invalid(text(
                        langs,
                        "plugin-capability-credentials-argv",
                        &[
                            ("capability", name.as_str().into()),
                            ("field", field.into()),
                            ("placeholder", super::provides::NAME_PLACEHOLDER.into()),
                        ],
                    )));
                }
            }
        }
    }
    Ok(())
}

fn first_duplicate(names: &[String]) -> Option<&str> {
    names.iter().enumerate().find_map(|(i, name)| {
        names[..i]
            .iter()
            .any(|prior| prior == name)
            .then_some(name.as_str())
    })
}

/// 还装不了的依赖形态：托管能力只由静态网页兑现，容器插件要它没人给。`models` 已由模型网关兑现。
pub fn unsupported_model_dependency(
    manifest: &Manifest,
    langs: &Languages,
) -> Result<(), super::install_error::InstallError> {
    // 托管能力（ADR-0080）只由静态网页兑现：容器插件要它没人给。
    let hosted_for_container = |name: &String| {
        manifest.runtime != super::manifest::Runtime::StaticWeb
            && lookup(name).is_some_and(|capability| capability.hosted.is_some())
    };
    if !manifest
        .requires
        .iter()
        .chain(&manifest.wants)
        .any(hosted_for_container)
    {
        return Ok(());
    }
    Err(super::install_error::InstallError::Unsupported(
        crate::l10n::text(langs, "plugin-install-capability-deps-unsupported", &[]),
    ))
}

#[cfg(test)]
mod tests;
