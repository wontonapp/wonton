//! 插件清单的服务端语义校验；类型和 serde 解析由 `wonton-protocol` 提供。

mod bots;
mod ext;
mod locales;
mod tunnel;
mod version;
mod webui;

use super::languages::Languages;
pub use super::manifest_agent::{AgentProtocol, AgentSpec};
pub use super::manifest_device::{DeviceClass, DeviceSlot, ManifestDevices};
pub use super::manifest_gpu_images::GpuImages;
pub(super) use super::manifest_mcp::DEFAULT_TOOL_TOTAL_SECONDS;
pub use super::manifest_mcp::{McpEndpoint, McpTransport};
pub use super::manifest_permission::PermissionExt;
pub use super::manifest_permission::{Access, Permission};
pub use super::manifest_remote::RemoteMcpSpec;
pub use super::manifest_static::{LinkSpec, StaticWebSpec};
use super::manifest_tabs;
pub use super::manifest_tabs::ManifestTab;
pub use super::manifest_widget::{MatrixWidget, WidgetEntry};
pub use super::requirements::{Arch, GpuNeed, Requirements};
pub use super::secret_spec::{
    CollectSecret, GenerateSecret, InputSecret, SecretEncoding, SecretSpec, ShowOwner,
};
pub use super::secret_spec::{MAX_SECRET_BYTES, is_secret_name};
pub(super) use locales::require_locales;
pub use wonton_protocol::manifest::{
    Accounts, BotProfile, BotServices, LocalizedTags, LocalizedText, MAX_ID_LEN, Manifest,
    ManifestError, OidcClient, OptionalPermission, PluginId, PluginKind, ProxyCredentials,
    RoleClaim, Runtime, Sso, TokenAuthMethod, WebUi,
};

/// 核心的权限计算和语义校验，不属于清单的线格式。
pub trait ManifestExt {
    fn gets_owner_identity(&self) -> bool;
    fn all_permissions(&self) -> impl Iterator<Item = &Permission>;
    fn optional_permission(&self, permission: &Permission) -> Option<&OptionalPermission>;
    fn effective_permissions(&self, enabled: &[Permission]) -> Vec<Permission>;
    fn validate(&self, langs: &Languages) -> Result<(), ManifestError>;
}

#[cfg(test)]
#[path = "manifest_tests.rs"]
mod manifest_tests;
