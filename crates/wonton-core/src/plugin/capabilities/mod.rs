//! 核心认识的能力表（ADR-0053）：清单的 `requires`/`wants` 和 `provides` 的键只能用表里的名字，
//! 或者按 `x-<作者>.<名字>` 格式自己定义的第三方能力。核心只按名字配对提供方和使用方。
//!
//! 转发约束：使用方经 `<名字>.wonton.internal` 的访问走模型网关同一条转发路径（WebSocket 升级、流式
//! 不缓冲、不限时），不得另起一套。

mod catalog;
mod install;
mod naming;
mod spec;
mod validate;

pub use catalog::{
    ALL, EGRESS_PROXY, JELLYFIN, MATRIX_RTC, MATRIX_RTC_PREFIX, MATRIX_SERVER_NAME_VAR,
    MEDIA_SOURCE, MODELS, PERSONAL_DATA, REMOTE_MCP, STATIC_WEB, TORRENT_CLIENT, WEB_STORAGE,
    has_no_consumer, lookup,
};
pub use install::unsupported_model_dependency;
pub use naming::{alias, is_third_party, var_key, var_url, variable_stem};
pub use spec::{Capability, Credentials, HostedForm, HostedMount};
pub use validate::{is_provided, is_self_provided, validate};

#[cfg(test)]
mod tests;
