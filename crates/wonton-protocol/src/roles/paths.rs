//! 角色、加入请求和应用开放范围的管理接口路径。

/// `GET`：[`super::RoleList`]。`POST`：请求体 [`super::RoleDraft`]，返回新建的 [`super::RoleDef`]。
pub const ROLES_PATH: &str = "/_wonton/api/roles";

/// 默认邀请角色的 ID：初始是“朋友”模板，权限最少（ADR-0088 第 4 节）。旧好友记录没有角色时也用它。
pub const DEFAULT_INVITE_ROLE: &str = "friend";

/// `PUT`：请求体 [`super::RoleDraft`]，返回 [`super::RoleDef`]。`DELETE`：还有人在用时回 409。
pub fn role_path(role_id: &str) -> String {
    format!("{ROLES_PATH}/{role_id}")
}

/// `PUT`：请求体 [`super::RoleAssignment`]，返回 [`super::RoleList`]。
pub const DEFAULT_INVITE_ROLE_PATH: &str = "/_wonton/api/roles/default-invite";

/// `PUT`：请求体 [`super::RoleAssignment`]，给一个成员分配角色。
pub fn member_role_path(username: &str) -> String {
    format!("{}/{username}/role", crate::MEMBERS_PATH)
}

/// `PUT`：请求体 [`super::RoleAssignment`]，给一个好友分配角色。`user_id` 是完整的 Matrix 用户 ID。
pub fn friend_role_path(user_id: &str) -> String {
    format!("/_wonton/api/friends/{user_id}/role")
}

/// `GET`：[`super::JoinRequestList`]，管理员能用。
pub const JOIN_REQUESTS_PATH: &str = "/_wonton/api/members/join-requests";

/// `POST`：同意这条加入请求，设备登记在这个人名下。
pub fn join_request_approve_path(id: &str) -> String {
    format!("{JOIN_REQUESTS_PATH}/{id}/approve")
}

/// `POST`：拒绝这条加入请求，邀请码一起作废。
pub fn join_request_reject_path(id: &str) -> String {
    format!("{JOIN_REQUESTS_PATH}/{id}/reject")
}

/// `GET`、`PUT`：[`super::PluginAudience`]。`PUT` 只收主人的设备。
pub fn plugin_audience_path(plugin_id: &str) -> String {
    format!("/_wonton/api/plugins/{plugin_id}/audience")
}
