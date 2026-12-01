//! 对外的一面：把选出的地址发给隧道，和启动后台的定时检测。

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::sync::Arc;

use super::INTERVAL;
use crate::plugin::manager::PluginManager;

impl PluginManager {
    /// 选出的局域网地址：隧道把它们宣告给手机，跟着检测结果变（ADR-0032）。
    pub fn lan_addresses(&self) -> tokio::sync::watch::Receiver<BTreeSet<IpAddr>> {
        self.lan.addresses.subscribe()
    }

    /// 核心启动后检测一次，之后每 [`INTERVAL`] 一次。
    pub fn spawn_lan_monitor(self: &Arc<Self>) {
        let this = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut ticks = tokio::time::interval(INTERVAL);
            loop {
                ticks.tick().await;
                let Some(manager) = this.upgrade() else {
                    return;
                };
                if let Err(e) = manager.lan_pass(&manager.owner_languages()).await {
                    tracing::warn!(error = %e, "检测局域网地址失败");
                }
            }
        });
    }
}
