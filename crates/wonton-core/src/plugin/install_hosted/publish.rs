//! 发布托管文件与安装记录：对换失败时撤回已经建过的目录和动过的文件。

use super::super::capabilities::WEB_STORAGE;
use super::super::hosted::Swapped;
use super::super::install_storage::{StorageNeed, storage_need};
use super::super::languages::Languages;
use super::super::lifecycle::Undo;
use super::super::manager::{InstallError, PluginManager, now_secs};
use super::super::manifest::Permission;
use super::super::package::PluginPackage;
use super::super::package::static_files::Problem;
use super::super::store::InstalledRecord;
use super::dirs::storage;
use super::providers::hosted_capability;

#[derive(Default)]
struct Publication {
    swapped: Option<Swapped>,
    storage_created: bool,
}

pub(super) struct PublishFailure {
    pub(super) error: InstallError,
    pub(super) cleanup_errors: Vec<String>,
}

impl PluginManager {
    pub(super) async fn publish(
        &self,
        package: &PluginPackage,
        granted: &[Permission],
        old: Option<&InstalledRecord>,
        langs: &Languages,
    ) -> Result<Undo, PublishFailure> {
        let mut publication = Publication::default();
        let id = &package.manifest.id;
        if let Err(error) = self
            .publish_inner(package, granted, old, &mut publication, langs)
            .await
        {
            let mut cleanup_errors = Vec::new();
            if publication.storage_created
                && let Err(cleanup) = self.hosted_dirs().remove(WEB_STORAGE.name, id)
            {
                cleanup_errors.push(cleanup.to_string());
            }
            if let Some(swapped) = publication.swapped
                && let Err(cleanup) = swapped.undo()
            {
                cleanup_errors.push(cleanup.to_string());
            }
            return Err(PublishFailure {
                error,
                cleanup_errors,
            });
        }
        if let Some(swapped) = publication.swapped {
            swapped.finish();
        }
        let mut undo = Undo::default();
        undo.record = Some(id.clone());
        undo.final_stage = Some(wonton_protocol::InstallStage::Preparing);
        if let Some(capability) = hosted_capability(&package.manifest) {
            undo.hosted.push((capability.to_owned(), id.clone()));
        }
        if publication.storage_created {
            undo.hosted.push((WEB_STORAGE.name.to_owned(), id.clone()));
        }
        Ok(undo)
    }

    async fn publish_inner(
        &self,
        package: &PluginPackage,
        granted: &[Permission],
        old: Option<&InstalledRecord>,
        publication: &mut Publication,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let manifest = &package.manifest;
        let mut hosted = Vec::new();
        publication.swapped = match hosted_capability(manifest) {
            Some(capability) => {
                let root = package.static_root().unwrap_or_default();
                let files = package
                    .static_files()
                    .cloned()
                    .ok_or_else(|| InstallError::Invalid(Problem::Missing.message(&root, langs)))?;
                let dirs = self.hosted_dirs();
                let (id, digest) = (manifest.id.clone(), package.digest());
                let swapped = tokio::task::spawn_blocking(move || {
                    let staged = dirs.stage(capability, &id, &digest, &files)?;
                    dirs.swap_in(capability, &id, staged)
                })
                .await
                .map_err(|e| storage(langs, &e))?
                .map_err(|e| storage(langs, &e))?;
                hosted.push(capability.to_owned());
                Some(swapped)
            }
            None => None,
        };
        publication.storage_created = match storage_need(manifest) {
            Some(StorageNeed::Required | StorageNeed::Wanted) => {
                self.prepare_storage(&manifest.id, langs)?
            }
            None => false,
        };
        // 数据跟着账本走：新版本不再要数据存储时，留着的数据照样记着，卸载时才知道要不要删。
        let had_storage = old.is_some_and(|old| old.hosted.iter().any(|c| c == WEB_STORAGE.name));
        if storage_need(manifest).is_some() || had_storage {
            hosted.push(WEB_STORAGE.name.to_owned());
        }
        // 与普通部署和卸载共用分配锁，避免两个插件得到相同标签。
        let _allocating = self.bot_allocation.lock().await;
        let record = InstalledRecord {
            lifecycle: old
                .map_or_else(super::super::recovery::running, |old| old.lifecycle.clone()),
            settings: Default::default(),
            settings_changed_ms: None,
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            source: package.source.clone(),
            files: package.files().clone(),
            granted_permissions: super::super::grant::recorded_grant(manifest, granted),
            enabled_permissions: Vec::new(),
            devices: Vec::new(),
            limits: Default::default(),
            lan_webui: false,
            relays: Vec::new(),
            firewalled: false,
            proxied: false,
            bundled: false,
            oidc_client_secret: None,
            installed_at: old.map_or_else(now_secs, |old| old.installed_at),
            origin: package.origin.clone(),
            entry_label: match old {
                Some(old) => old.entry_label.clone(),
                None => self.install_entry_label(&manifest.id)?,
            },
            clients_entries: old.map_or_else(Default::default, |old| old.clients_entries),
            setup_done_ever: old.is_some_and(|old| old.setup_done_ever),
            written_by: old.and_then(|old| old.written_by.clone()),
            ask_every_update: old.is_some_and(|old| old.ask_every_update),
            static_files: package.static_hashes().clone(),
            hosted,
            gpu_vendor: old.and_then(|old| old.gpu_vendor),
        };
        self.store.save(&record)?;
        Ok(())
    }
}
