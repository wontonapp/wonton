//! `wonton-core init <安装目录> <基础域名>`：正式安装时由安装脚本在核心镜像里执行（`deploy/install/`），生成各组件的
//! 密钥和 Tuwunel 的配置，写出 compose 文件。
//!
//! - 已有的密钥一律不动，重复执行（重装、升级）不会让已配对的设备和 Matrix 账号失效。
//! - compose 文件和 Tuwunel 的配置由代码决定，每次都按当前版本重写；Matrix 的 `server_name` 第一次定下后记在
//!   `secrets/matrix-server-name`，之后不能改，要的和记下的不一致时拒绝（ADR-0009 的“Matrix 的服务器名”）。
//! - 密钥在 `secrets/`（0700，文件 0600），主机上不需要 openssl。

use std::path::PathBuf;

mod files;
mod init;
mod keys;
mod name;
mod tuwunel;

pub(crate) use files::{write_private, write_public};
pub use init::init;
#[cfg(test)]
pub(crate) use init::init_with;
pub(crate) use name::validate_server_name;

/// 正式安装的 compose 文件，随核心的版本走。
pub const COMPOSE: &str = include_str!("../../../deploy/install/compose.yaml");
/// 主机上的 `wonton` 命令（`sudo wonton pair`），也随核心的版本走：升级时跟着换。
pub const CLI: &str = include_str!("../../../deploy/install/wonton");

/// 写出或保留的文件。
#[derive(Debug, Default)]
pub struct Report {
    pub created: Vec<PathBuf>,
    pub kept: Vec<PathBuf>,
}

#[cfg(test)]
mod entry_mode_tests;

#[cfg(test)]
mod peer_tls_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tuwunel_tests;
