use std::path::PathBuf;
use std::time::Duration;

use super::types::{ConfigError, invalid};

/// 插件安装等待容器就绪的默认期限。
pub const DEFAULT_INSTALL_TIMEOUT: Duration = Duration::from_secs(300);

/// 宿主网络中继的 unix 套接字默认放这里：`sun_path` 只有 108 字节，套接字不能跟着数据目录的长度走。
pub const DEFAULT_RELAY_DIR: &str = "/run/wonton/relay";

pub(super) fn host_dev(
    configured: Option<String>,
    on_host: bool,
) -> Result<Option<PathBuf>, ConfigError> {
    match configured {
        Some(path) if !path.starts_with('/') => Err(invalid("WONTON_HOST_DEV", "必须是绝对路径")),
        Some(path) => Ok(Some(PathBuf::from(path))),
        None if on_host => Ok(Some(PathBuf::from("/dev"))),
        None => Ok(None),
    }
}

pub(super) fn host_udev(
    configured: Option<String>,
    on_host: bool,
) -> Result<Option<PathBuf>, ConfigError> {
    match configured {
        Some(path) if !path.starts_with('/') => Err(invalid("WONTON_HOST_UDEV", "必须是绝对路径")),
        Some(path) => Ok(Some(PathBuf::from(path))),
        None if on_host => Ok(Some(PathBuf::from("/run/udev"))),
        None => Ok(None),
    }
}

pub(super) fn docs_dir(configured: Option<String>) -> PathBuf {
    configured.map_or_else(|| crate::help::DEFAULT_DOCS.into(), PathBuf::from)
}
