//! 主人的身份：用户名、显示名、邮箱和时区的规则，以及记进数据目录的记录。用户名装好后不变（ADR-0022），显示名和邮箱在
//! App 里填（ADR-0030）。

use std::path::PathBuf;
use std::sync::RwLock;

mod lock;
mod names;
mod record;
mod store;
mod time_zone;

pub use lock::{check_before_install, lock_username, recorded_name};
pub use names::{check_not_reserved, check_username, friend_email, internal_email};
pub use time_zone::check_time_zone;

/// 没配 `WONTON_OWNER_NAME`、数据目录里也没有记录时的用户名。
pub const DEFAULT_USERNAME: &str = "owner";

/// 主人或家人的身份；真实邮箱只用于资料读写，插件身份统一派生内部邮箱。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub username: String,
    /// 还没填时是用户名：应用要显示点什么，用户名是真的，不另外编一个。
    pub display_name: String,
    /// 资料页保存的真实邮箱，不向插件公开（ADR-0056）。
    pub email: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum LockError {
    #[error(
        "WONTON_OWNER_NAME 是 {configured}，但这台服务器的用户名是 {recorded}（记在 {}）。用户名装好后不能改：\
         Matrix 账号和插件里的账号都挂在它上面。把 WONTON_OWNER_NAME 改回 {recorded} 或者删掉它；要换用户名只能用新的\
         数据目录重新安装",
        path.display()
    )]
    Mismatch {
        configured: String,
        recorded: String,
        path: PathBuf,
    },
    #[error("WONTON_OWNER_NAME 不能用：{0}")]
    Reserved(String),
    #[error("身份记录 {} 读不了：{message}。核心不覆盖它：从备份恢复这个文件", path.display())]
    Unreadable { path: PathBuf, message: String },
    #[error("写不进身份记录 {}：{source}", path.display())]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// 保存资料失败。
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("{0}")]
    Invalid(String),
    #[error("写不进身份记录 {}：{source}", path.display())]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// 记在数据目录里的身份。显示名和邮箱随时会改，用的地方每次都从这里取，不留副本。
#[derive(Debug)]
pub struct OwnerStore {
    state_dir: PathBuf,
    username: String,
    profile: RwLock<(Option<String>, Option<String>)>,
}

#[cfg(test)]
mod tests;
