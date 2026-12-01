//! 托管目录：提供方挂载前的建立、卸载时的删除；数据存储的目录和容器插件的应用数据一样，`purge` 时才删。

use super::super::capabilities::{self, WEB_STORAGE};
use super::super::hosted::HostedDirs;
use super::super::install_storage::storage_error;
use super::super::languages::Languages;
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::{Manifest, PluginId};

impl PluginManager {
    pub(in crate::plugin) fn hosted_dirs(&self) -> HostedDirs {
        HostedDirs::new(&self.cfg.data_dir)
    }

    /// 提供方的容器挂托管目录之前，目录要先在（否则 Docker 以 root 建一个空目录）。
    pub(in crate::plugin) fn prepare_hosted_roots(
        &self,
        manifest: &Manifest,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let Some(provides) = &manifest.provides else {
            return Ok(());
        };
        for name in provides.capabilities.keys() {
            if capabilities::lookup(name).is_some_and(|c| c.hosted.is_some()) {
                self.hosted_dirs()
                    .ensure_capability(name)
                    .map_err(|e| storage(langs, &e))?;
            }
        }
        Ok(())
    }

    /// 卸载时照记录（副作用账本）撤掉托管目录。数据存储的目录和容器插件的应用数据一样，`purge` 时才删。
    pub(in crate::plugin) fn remove_hosted(
        &self,
        id: &PluginId,
        purge: bool,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        // 记录读不出来（损坏的记录也要卸得掉）时没有账本可看：子目录按插件 ID 命名、只属于它，托管形态的
        // 都删，数据存储照 `purge`。
        let hosted = match self.store.load(id) {
            Ok(Some(record)) => record.hosted,
            Ok(None) => return Ok(()),
            Err(e) => {
                tracing::warn!(plugin = %id, error = %e, "读不出安装记录，按托管形态清理");
                capabilities::ALL
                    .iter()
                    .filter(|c| c.hosted.is_some_and(|h| purge || h.runtime.is_some()))
                    .map(|c| c.name.to_owned())
                    .collect()
            }
        };
        let dirs = self.hosted_dirs();
        for capability in hosted
            .iter()
            .filter(|capability| purge || *capability != WEB_STORAGE.name)
        {
            dirs.remove(capability, id)
                .map_err(|e| storage(langs, &e))?;
        }
        Ok(())
    }
}

pub(super) fn storage(langs: &Languages, error: &dyn std::fmt::Display) -> InstallError {
    storage_error(langs, error)
}
