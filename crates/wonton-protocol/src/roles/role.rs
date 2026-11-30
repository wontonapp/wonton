//! 角色的定义、改动请求和角色页。

use serde::{Deserialize, Serialize};

use super::Permissions;

/// 内置的模板。主人新建的角色没有模板。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum RoleTemplate {
    Admin,
    Family,
    Child,
    Friend,
    #[serde(other)]
    Other,
}

/// 一个角色。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RoleDef {
    /// 核心分配、改名也不变的 ID。
    pub id: String,
    /// 主人起的名字；模板的名字由壳按 [`Self::template`] 本地化，主人改过名后用这个。
    pub name: String,
    /// 从哪个模板来；主人新建的为空。
    pub template: Option<RoleTemplate>,
    pub permissions: Permissions,
    /// 用这个角色的成员和好友的人数。
    pub people: u32,
}

/// [`super::ROLES_PATH`] 的 `GET`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RoleList {
    pub roles: Vec<RoleDef>,
    /// 别的管理员发邀请时新人拿的角色（[`RoleDef::id`]）。
    pub default_invite_role: String,
}

/// 新建或修改角色。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RoleDraft {
    /// 去掉首尾空白后不能为空，不能和别的角色重名。
    pub name: String,
    /// 没写时按最严的算。
    #[serde(default)]
    pub permissions: Permissions,
}

/// 给一个人分配角色，或设邀请用的默认角色。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RoleAssignment {
    pub role_id: String,
}

/// 角色页：全部角色和默认邀请角色。还没取到过时列表为空（模板总在，空只表示没取）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RolesViewModel {
    /// 正在取；期间显示上次取到的列表。
    #[serde(default)]
    pub loading: bool,
    #[serde(default)]
    pub roles: Vec<RoleDef>,
    /// 别的管理员发邀请时新人拿的角色；还没取到时为空。
    #[serde(default)]
    pub default_invite_role: Option<String>,
    /// 最近一次操作失败的原因；下一次成功时清空。
    #[serde(default)]
    pub problem: Option<crate::FamilyProblem>,
}
