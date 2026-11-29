use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use wonton_protocol::MemberStatus;

use super::join_requests;
use super::lifecycle::Lifecycle;
use wonton_tunnel::pair::PairingSecret;

/// 记录里没有角色时算“朋友”：权限最少，不冒充家人或管理员。
fn default_role_id() -> String {
    crate::roles::DEFAULT_INVITE_ROLE.to_owned()
}

#[derive(Debug, thiserror::Error)]
pub enum MembersError {
    #[error("读写家人记录 {path} 失败：{source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("家人记录 {path} 已损坏：{message}")]
    Corrupt { path: PathBuf, message: String },
    #[error("{0}")]
    Invalid(String),
    #[error("没有这个家人：{0}")]
    NotFound(String),
    #[error("{0} 已被移除：移除后的家人不能出码")]
    Removed(String),
    #[error(transparent)]
    Device(#[from] crate::device::DeviceError),
    #[error("这台设备已经登记，不能改变归属")]
    DeviceRegistered,
}

/// 成员变化通知。收尾根据持久记录重算，不依赖事件可靠送达。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberEvent {
    Joined {
        username: String,
    },
    Removed {
        username: String,
        delete_home: bool,
        keep_bot_data: bool,
    },
}

/// 一个家人，存进 `members.json` 的写法。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberRecord {
    pub username: String,
    /// Matrix 用户 ID，邀请时按当时的 `server_name` 拼好。
    pub user_id: String,
    /// 邀请时主人填的，家人加入后由他自己改。
    pub display_name: String,
    /// 谁邀请的（显示名）；测试造的记录或还没有时为空。
    #[serde(default)]
    pub invited_by: Option<String>,
    /// 家人自己填；没填时没有。填过以后只能改，不能清空（规则同 ADR-0030）。
    #[serde(default)]
    pub email: Option<String>,
    pub status: MemberStatus,
    /// 他的角色（`roles.json` 的 ID）。记录里没有这一项时按权限最少的默认角色算。
    #[serde(default = "default_role_id")]
    pub role_id: String,
    /// 邀请时选择创建私人 Bot；角色也必须允许。
    #[serde(default)]
    pub wants_private_bot: bool,
    /// 他的私人 Bot；还没建时为空。
    #[serde(default)]
    pub private_bot: Option<wonton_protocol::BotRef>,
    /// 还有效的配对码：密钥的 SHA-256（十六进制小写）和过期时间（Unix 毫秒）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairing_code_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairing_code_expires_at_ms: Option<u64>,
}

impl MemberRecord {
    /// 测试里记一个家人：用户名、显示名和用户 ID 由用户名派生，状态“已邀请”，其余按最小。
    /// 只有测试用，生产走邀请。
    #[cfg(test)]
    pub fn for_test(username: &str) -> Self {
        Self {
            username: username.to_owned(),
            user_id: format!("@{username}:test"),
            display_name: username.to_owned(),
            invited_by: None,
            email: None,
            status: MemberStatus::Invited,
            role_id: default_role_id(),
            wants_private_bot: true,
            private_bot: None,
            pairing_code_hash: None,
            pairing_code_expires_at_ms: None,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct Stored {
    pub(super) members: Vec<MemberRecord>,
    #[serde(default)]
    pub(super) joins: Vec<join_requests::StoredJoin>,
    #[serde(default)]
    pub(super) lifecycle: std::collections::BTreeMap<String, Lifecycle>,
}

/// 发出去的归家人的码。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedCode {
    pub secret: PairingSecret,
    /// 什么时候过期（Unix 毫秒）。
    pub expires_at_ms: u64,
}

/// 家人记录。整份重写、随数据目录备份恢复；用户名固定、不复用（ADR-0022）。
pub struct Members {
    pub(super) path: PathBuf,
    pub(super) members: Mutex<Stored>,
    pub(super) events: tokio::sync::broadcast::Sender<MemberEvent>,
    pub(super) now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl std::fmt::Debug for Members {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Members")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}
