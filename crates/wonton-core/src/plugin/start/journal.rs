//! 插件表上的启动状态：检查能否开始、记下开始前的状态，按 [`Started`] 收尾成运行或降级。

use std::collections::BTreeSet;

use crate::l10n;

use super::super::languages::Languages;
use super::super::manager::{
    Deployed, Entry, Health, InstallError, PluginManager, PluginStatus, PluginView, busy, now_secs,
};
use super::super::manifest::PluginId;
use super::super::models::uses_models;

pub(super) struct Started {
    pub(super) health: Health,
    pub(super) serving: BTreeSet<String>,
    pub(super) deployed: Option<Deployed>,
}

impl PluginManager {
    pub(super) fn finish_start(
        &self,
        id: &PluginId,
        result: Result<Started, InstallError>,
        langs: &Languages,
    ) -> (Result<(PluginView, bool), InstallError>, bool) {
        let recovered;
        let mut plugins = self.plugins.write().expect("插件表锁中毒");
        let entry = plugins.get_mut(id).expect("启动期间其他操作不能删除插件");
        let result = match result {
            Ok(Started {
                health,
                serving,
                deployed,
            }) => {
                let started = deployed.is_some();
                recovered = started;
                if let Some(deployed) = deployed {
                    let listed = entry.listed.clone().expect("启动前检查了插件记录");
                    *entry = Entry::running(listed, deployed);
                } else {
                    entry.status = PluginStatus::Running;
                    entry.health = Some(health);
                    entry.serving = serving;
                    entry.checked_at = now_secs();
                }
                let probe = started
                    && entry
                        .listed
                        .as_ref()
                        .is_some_and(|l| uses_models(&l.manifest));
                Ok((self.view(id, entry), probe))
            }
            Err(error) => {
                recovered = false;
                entry.status = PluginStatus::Degraded {
                    reason: l10n::text(
                        langs,
                        "plugin-install-start-failed",
                        &[("error", error.to_string().into())],
                    ),
                };
                entry.health = None;
                entry.follows_containers = true;
                entry.checked_at = now_secs();
                Err(error)
            }
        };
        drop(plugins);
        (result, recovered)
    }

    pub(super) fn begin_start(
        &self,
        id: &PluginId,
        langs: &Languages,
    ) -> Result<PluginStatus, InstallError> {
        let mut plugins = self.plugins.write().expect("插件表锁中毒");
        let entry = plugins
            .get_mut(id)
            .ok_or_else(|| InstallError::not_installed(langs, id))?;
        if let Some(error) = busy(id, &entry.status, langs) {
            return Err(error);
        }
        if self.lan.is_rebuilding(id) {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-install-conflict-rebuilding",
                &[("id", id.to_string().into())],
            )));
        }
        if let PluginStatus::Degraded { reason } = &entry.status
            && !entry.follows_containers
            && !self.recovery_pending(id)
        {
            return Err(InstallError::Conflict(reason.clone()));
        }
        if entry.listed.is_none() {
            return Err(InstallError::RecordUnusable(l10n::text(
                langs,
                "plugin-install-record-unusable",
                &[],
            )));
        }
        if !self.lan.begin(id) {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-install-conflict-rebuilding",
                &[("id", id.to_string().into())],
            )));
        }
        let before = entry.status.clone();
        Ok(before)
    }
}
