//! 插件商店和已安装的插件（ADR-0017 的“接口：App 和核心”）。
//!
//! 核心的管理接口（`/_wonton/api/` 下）收发这里的类型；客户端核心把它们放进 [`PluginsViewModel`] 交给壳。文字由核心按
//! 请求的 `Accept-Language` 挑好语言，壳原样显示。图片都经核心处理成位图（[`PluginImage`]），壳不直接取插件给的图片。
//!
//! 核心可能比 App 新：核心多给的字段被忽略；枚举遇到不认识的取值时落到 `Other` 或 `Unknown`，不让整份列表解析失败。

mod author;
mod capability_deps;
mod detail;
mod forms;
pub mod hint;
mod image;
mod install;
mod installed;
mod lifecycle;
mod limits;
mod owner_secrets;
mod problem;
mod remote_mcp;
mod requirement;
pub mod store;
mod trust;
mod view_model;
mod widget;
pub use author::{PluginAuthor, PluginWriter};
pub use install::{
    InstallFailure, InstallPreview, InstallProgress, InstallRequest, InstallSource, InstallStage,
    UpgradeOffer, UpgradeRequest,
};
pub use lifecycle::{PluginDesiredState, PluginLifecycle, PluginRecovery, PluginRecoveryStage};
pub use remote_mcp::{
    RemoteAuth, RemoteAuthorization, RemoteMcpDetail, RemoteMcpPreview, RemoteOauthGrant,
    RemoteOauthStart, plugin_remote_oauth_finish_path, plugin_remote_oauth_start_path,
    remote_oauth_start_path,
};
pub use view_model::{PluginsViewModel, StorageUsage, StoreLoadState};
mod permission;
pub(super) mod ports;
mod secret_input;
mod settings;
mod start;
mod takeover;
#[path = "task.rs"]
mod task;
mod tool_policy;
pub use capability_deps::{
    BlockedCategory, CapabilityDefaultChoice, CapabilityProvider, CapabilityProviderRef,
    CapabilityProviderSettings, CapabilitySetting, ConsumerCapabilityChoice,
    ConsumerCapabilitySetting, DependencyNextStep, InUseError, InstallProvider, InstallTogether,
    MissingCapability, SelectedProvider, UninstallOutcome, UninstallPreview, UninstallRequest,
};
pub use detail::{
    AskEveryUpdate, LanClient, LanWebuiOffer, PluginDetail, PluginDetailOutcome, PluginDetailRoute,
    PluginMediaGrant,
};
pub use forms::{PluginKind, PluginRuntime, PluginScope, SecurityTier, plugin_scope_path};
pub use image::{PluginIcon, PluginImage};
pub use installed::{InstalledPlugin, InstalledPlugins, PluginHealth, PluginState};
pub use limits::PluginLimits;
pub use owner_secrets::{OwnerPluginSecret, OwnerPluginSecretValue, OwnerPluginSecrets};
pub use owner_secrets::{
    OwnerSecretFailure, OwnerSecretProblem, OwnerSecretView, OwnerSecretsView,
};
pub use permission::{
    PermissionLine, PermissionOpened, PermissionRisk, PermissionUpdate, PluginDevice,
    PluginDeviceKind, PluginGrantedDevice,
};
pub use problem::{PluginFailure, PluginProblem};
pub use requirement::{RequirementLine, RequirementStatus};
pub use secret_input::{
    SecretInput, SecretInputState, SecretUpdate, SecretValues, secret_input_path,
};
pub use settings::{
    PluginSettingField, PluginSettingKind, PluginSettingOption, PluginSettingsUpdate,
    PluginSettingsView, SettingValue, SettingValues, SettingsFieldError, SettingsFieldProblem,
    SettingsFieldProblemKind, SettingsForm, SettingsInvalidError, SettingsProblem,
    SettingsSchemaError, SettingsSchemaProblem, SettingsSchemaProblemKind, plugin_settings_path,
    plugin_settings_preview_path,
};
pub use start::{PluginStart, PluginStartState, RoomPlugin};
pub use store::{
    AddSourceRequest, AddedSource, MAX_PLUGIN_ARCHIVE_BYTES, SourceKind, StoreFailure, StoreItem,
    StoreListing, StoreProblem, StoreSection, StoreUnreadable,
};
pub use takeover::{PluginTakeover, TakeoverState};
pub use task::{PluginOperation, PluginTask, PluginTaskNextStep, PluginTaskState, UpgradeResult};
pub use tool_policy::{
    AddedTools, BotSwitch, OpenWindow, ToolAccess, ToolPolicyEntry, ToolPolicyView,
};
pub use trust::PluginTrust;
pub use widget::{PluginWidget, RoomWidget, WidgetCapability, WidgetCapabilityLevel, WidgetEntry};

#[cfg(test)]
mod tests;
