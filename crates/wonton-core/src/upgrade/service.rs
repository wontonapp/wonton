//! 核心这边的升级：查新版本、发起、取消，看住升级器，升级没结束时冻结插件（ADR-0025）。
//!
//! 对外只有这里的类型和 [`Upgrades`] 的方法；实现按职责分在子模块。

mod background;
mod init;
mod start;
mod status;
mod supervise;
mod version_check;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};

use tokio::sync::watch;
use wonton_protocol::CoreUpgradeCheck;

use super::host::{Host, HostError};

/// 正式安装时 compose 传进来的设置。
#[derive(Debug, Clone)]
pub struct UpgradeConfig {
    /// `WONTON_CORE_SOURCE`。
    pub source: Option<String>,
    /// `WONTON_INSTALL_DIR`。
    pub install_dir: Option<PathBuf>,
    pub data_dir: PathBuf,
    pub core_container: Option<String>,
    /// 设了实例名的核心不能一键升级（ADR-0011）。
    pub has_instance: bool,
}

impl UpgradeConfig {
    fn is_installed(&self) -> bool {
        self.source.is_some()
            && self.install_dir.is_some()
            && self.core_container.is_some()
            && !self.has_instance
    }
}

/// 接口拒绝的原因。
#[derive(Debug, thiserror::Error)]
pub enum UpgradeError {
    #[error("{0}")]
    Changed(String),
    #[error("{0}")]
    NotReady(String),
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    TooLate(String),
    #[error("{0}")]
    Upstream(String),
    #[error("{0:#}")]
    Storage(anyhow::Error),
}

impl UpgradeError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Changed(_) => "changed",
            Self::NotReady(_) => "not_ready",
            Self::Busy(_) => "busy",
            Self::TooLate(_) => "too_late",
            Self::Upstream(_) => "upstream",
            Self::Storage(_) => "storage",
        }
    }
}

impl From<HostError> for UpgradeError {
    fn from(e: HostError) -> Self {
        Self::Upstream(e.to_string())
    }
}

/// 正在运行的核心。
#[derive(Debug, Clone)]
pub struct Running {
    pub image_id: String,
    pub config_image: String,
    pub digest: Option<String>,
    pub version: Option<String>,
    pub size: u64,
}

pub struct Upgrades {
    pub(super) config: UpgradeConfig,
    pub(super) host: Arc<dyn Host>,
    pub(super) check: Mutex<CoreUpgradeCheck>,
    pub(super) checking: AtomicBool,
    pub(super) next_check: Mutex<u64>,
    pub(super) starting: tokio::sync::Mutex<()>,
    pub(super) running: OnceLock<Running>,
    pub(super) frozen: watch::Sender<bool>,
}
