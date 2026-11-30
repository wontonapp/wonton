//! 角色和权限项（ADR-0088）：主人在角色之外；其余每个人一个角色，角色是一组逐项勾选的权限。
//!
//! - [`ROLES_PATH`] 和 [`role_path`]：主人建、改、删角色；[`member_role_path`]、[`friend_role_path`]：主人给人分配角色；
//!   [`DEFAULT_INVITE_ROLE_PATH`]：别的管理员发邀请时新人拿的角色。这几个接口只收主人的设备。
//! - [`JOIN_REQUESTS_PATH`] 之下：管理员看、同意、拒绝扫码加入的请求。
//! - [`plugin_audience_path`]：哪些角色能打开一个插件。
//! - 给插件看的只有能力（[`Capability`]），不是角色名：OIDC 的 `groups`、[`TOOL_CALL_CAPABILITIES_META`]、
//!   [`CAPABILITIES_HEADER`]；Bot 的容器另有 [`BOT_AI_LEVEL_ENV`]。
//!
//! 接口路径在 `paths`，给插件看的能力在 `capability`，权限项和判断在 `permissions`，应用范围在 `scope`，
//! 角色和角色页在 `role`，加入请求在 `join`，插件开放范围在 `audience`；这里只留 re-export。
//!
//! 核心可能比 App 新：多给的字段被忽略；枚举遇到不认识的取值时落到 `Other`，按最严的处理。

mod audience;
mod capability;
mod join;
mod paths;
mod permissions;
mod role;
mod scope;
#[cfg(test)]
#[path = "roles_tests.rs"]
mod tests;

pub use audience::{
    PluginAudience, PluginAudienceChoice, PluginAudienceNotice, PluginAudienceView,
};
pub use capability::{
    BOT_AI_LEVEL_ENV, CAPABILITIES_HEADER, Capability, OIDC_USER_GROUP, TOOL_CALL_CAPABILITIES_META,
};
pub use join::{JoinOutcome, JoinRequest, JoinRequestList};
pub use paths::{
    DEFAULT_INVITE_ROLE, DEFAULT_INVITE_ROLE_PATH, JOIN_REQUESTS_PATH, ROLES_PATH,
    friend_role_path, join_request_approve_path, join_request_reject_path, member_role_path,
    plugin_audience_path, role_path,
};
pub use permissions::{
    AiLevel, Gate, PERMISSION_REQUIRED, PermissionItem, PermissionRequired, Permissions,
};
pub use role::{RoleAssignment, RoleDef, RoleDraft, RoleList, RoleTemplate, RolesViewModel};
pub use scope::{AdminScope, AppScope};
