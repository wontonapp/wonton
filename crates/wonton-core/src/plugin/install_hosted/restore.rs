//! 核心启动时恢复不起容器的插件：静态网页的子目录不在就如实标异常。

use super::super::capabilities::WEB_STORAGE;
use super::super::languages::Languages;
use super::super::listed::Listed;
use super::super::manager::{Entry, PluginManager, PluginStatus};
use super::super::package::PluginPackage;
use super::super::store::InstalledRecord;
use super::install::running;
use crate::l10n;

impl PluginManager {
    /// 核心启动时恢复不起容器的插件：静态网页的子目录不在就如实标异常（重装能修好），提供方的状态由
    /// [`super::providers::effective_status`] 现看。
    pub(in crate::plugin) fn restore_containerless(
        &self,
        package: &PluginPackage,
        record: &InstalledRecord,
        langs: &Languages,
    ) -> Entry {
        let listed = Listed::of_record(package, record);
        if record.lifecycle.desired == wonton_protocol::PluginDesiredState::Stopped {
            return Entry::stopped(listed);
        }
        let missing = record
            .hosted
            .iter()
            .find(|capability| !self.hosted_dirs().exists(capability, &record.id));
        match missing {
            Some(capability) => {
                let key = if capability == WEB_STORAGE.name {
                    "plugin-hosted-data-missing"
                } else {
                    "plugin-hosted-dir-missing"
                };
                let reason = l10n::text(langs, key, &[("capability", capability.as_str().into())]);
                Entry::new(listed, PluginStatus::Degraded { reason }, None)
            }
            None => running(listed),
        }
    }
}
