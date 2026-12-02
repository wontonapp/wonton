//! 构造升级服务，以及读它的设置和冻结状态。

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::watch;
use wonton_protocol::CoreUpgradeCheck;

use super::super::check::channel;
use super::super::host::Host;
use super::super::state::{self, Layout};
use super::{UpgradeConfig, Upgrades};
use crate::plugin::languages::Languages;

impl Upgrades {
    pub fn new(config: UpgradeConfig, host: Arc<dyn Host>) -> Self {
        let check = match config.source.as_deref() {
            _ if !config.is_installed() => CoreUpgradeCheck::NotInstalled,
            Some(source) if channel(source).is_none() => CoreUpgradeCheck::Pinned,
            _ => CoreUpgradeCheck::NotChecked,
        };
        let this = Self {
            config,
            host,
            check: Mutex::new(check),
            checking: AtomicBool::new(false),
            next_check: Mutex::new(0),
            starting: tokio::sync::Mutex::new(()),
            running: OnceLock::new(),
            frozen: watch::Sender::new(false),
        };
        // 插件管理器恢复之前就要知道：新核心可能正处在升级的观察期里。
        match state::load(&this.layout().state_path(), &this.owner_languages()) {
            Ok(Some(last)) => this.frozen.send_replace(last.freezes_plugins()),
            Ok(None) => false,
            Err(e) => {
                tracing::error!(error = %format!("{e:#}"), "读不懂升级状态文件，当作没有在升级");
                false
            }
        };
        this
    }

    /// 后台自己写文字（检查、看住升级器）用主人最近一次请求的语言（ADR-0043）。
    pub(in crate::upgrade) fn owner_languages(&self) -> Languages {
        crate::plugin::store::read_owner_languages(&self.config.data_dir)
    }

    pub(in crate::upgrade) fn layout(&self) -> Layout {
        Layout {
            install_dir: self.config.install_dir.clone().unwrap_or_default(),
            data_dir: self.config.data_dir.clone(),
        }
    }

    /// 升级没结束时是真：插件管理器据此拒绝安装和卸载。
    pub fn frozen(&self) -> watch::Receiver<bool> {
        self.frozen.subscribe()
    }

    /// 等到不再冻结。预装插件要等它：升级没结束时不预装（ADR-0025）。
    pub async fn wait_released(&self) {
        let mut frozen = self.frozen.subscribe();
        // 发送端活得和 self 一样久，这里的 wait_for 不会失败。
        let _ = frozen.wait_for(|frozen| !*frozen).await;
    }

    pub(in crate::upgrade) fn set_check(&self, check: CoreUpgradeCheck) {
        *self.check.lock().expect("升级检查的锁中毒") = check;
    }

    pub(super) fn current_check(&self) -> CoreUpgradeCheck {
        self.check.lock().expect("升级检查的锁中毒").clone()
    }
}
