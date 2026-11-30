use std::path::PathBuf;

use crate::plugin::PluginId;
use crate::plugin::hostdir::Owner;

/// 文件服务的目录。
#[derive(Debug, Clone)]
pub struct FilesConfig {
    /// Data root containing core/home; independent from the file registry directory.
    pub data_dir: PathBuf,
    /// 核心数据目录下的 `core/files`。
    pub dir: PathBuf,
    /// 共享文件夹的根目录。
    pub shares_dir: PathBuf,
    /// 共享文件夹的属主（`PUID:PGID`）。
    pub owner: Owner,
}

/// 登记文件的 Bot。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotRef {
    /// Bot 的名字（Matrix 用户名）。
    pub name: String,
    pub plugin: PluginId,
}
