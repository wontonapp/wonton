//! 角色（ADR-0088）：记录在 `core/roles.json`，写法照 `members.json`：整份重写、0600、启动时读回。
//! 主人有全部权限、在角色之外；其余每个人一个角色。四个模板是新建角色的起点，谁在用、是默认邀请角色时删不掉。
//!
//! 记录读写和自检在 [`store`]、模板初值在 [`templates`]，增删改在 [`records`]，插件的开放范围在 [`audience`]。

mod audience;
mod records;
mod store;
mod templates;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use wonton_protocol::{Permissions, RoleTemplate};

use store::Stored;

/// 同时存在的角色上限：家里人一只手数得过来，给壳一张能滚动的完整列表。
pub const MAX_ROLES: usize = 64;

/// 默认邀请角色（ADR-0088 第 4 节）：别的管理员发邀请时新人拿它，权限最少，删不掉。
pub use wonton_protocol::DEFAULT_INVITE_ROLE;

/// 一个角色在 `roles.json` 里的写法。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleRecord {
    /// 核心分配、改名也不变的 ID。
    pub id: String,
    /// 主人起的名字；模板没改过名时为空，壳按 [`Self::template`] 本地化。
    #[serde(default)]
    pub name: String,
    /// 从哪个模板来；主人新建的角色没有。
    #[serde(default)]
    pub template: Option<RoleTemplate>,
    pub permissions: Permissions,
}

#[derive(Debug, thiserror::Error)]
pub enum RolesError {
    #[error("读写角色记录 {path} 失败：{source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("角色记录 {path} 已损坏：{message}")]
    Corrupt { path: PathBuf, message: String },
    #[error("{0}")]
    Invalid(String),
    #[error("累计的角色已经到上限 {MAX_ROLES} 个")]
    TooMany,
    #[error("已经有同名的角色：{0}")]
    DuplicateName(String),
    #[error("没有这个角色：{0}")]
    NotFound(String),
    #[error("角色 {0} 还有人在用，先给别人换掉")]
    InUse(String),
    #[error("默认邀请角色不能删，先把默认换成别的角色")]
    DefaultRole,
}

/// 角色记录。整份重写、随数据目录备份恢复；四个模板在第一次启动时写进去（ADR-0088 第 3 节）。
pub struct Roles {
    /// 内存里的记录没有落盘路径（[`Self::initial`]），改动只留在进程里。
    path: Option<PathBuf>,
    state: Mutex<Stored>,
}
