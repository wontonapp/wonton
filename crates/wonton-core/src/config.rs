//! 核心配置，全部来自环境变量（见 `deploy/dev/core/README.md`）。

mod defaults;
mod hosts;
mod parse;
mod read;
mod relays;
mod types;
mod validate;

#[cfg(test)]
use crate::plugin::network_pool;
pub use defaults::{DEFAULT_INSTALL_TIMEOUT, DEFAULT_RELAY_DIR};
pub use hosts::{
    FILE_HOOKS_HOST, HostKind, PLUGIN_AUTH_HOST, PLUGIN_HEALTH_HOST, PLUGIN_MATRIX_HOST,
    PLUGIN_MCP_HOST, PLUGIN_MODELS_HOST, PLUGIN_NOTIFY_HOST, PLUGIN_SMTP_HOST, PUSH_GATEWAY_HOST,
    PublicUrls,
};
pub use types::{Config, ConfigError, MatrixConfig, OidcProviderConfig};
pub use validate::{check_owner_settings, http_authority};

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
