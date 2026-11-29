use super::super::github_source::{self, SourceRef, Trust, Wanted};
use super::super::languages::Languages;
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::PluginId;
use super::super::package::PluginPackage;
use super::super::store::InstalledRecord;
use super::super::storefront::index::{Index, Listed as IndexListed};
use super::errors::index_unavailable;
use super::versions::{newer, pinned};

/// 记录里的插件包。
pub(in crate::plugin) fn installed_package(
    record: &InstalledRecord,
    langs: &Languages,
) -> Result<PluginPackage, InstallError> {
    Ok(record.package(langs)?)
}

impl PluginManager {
    /// 官方索引里对应这个插件的一项：按来源装的看仓库；随核心预装的没有来源，看插件 ID。上传的不算。
    pub(super) fn official_entry<'a>(
        &self,
        index: &'a Index,
        record: &InstalledRecord,
    ) -> Option<&'a IndexListed> {
        match &record.origin {
            // 经第三方索引装的只看那个索引，官方也收录了同一个仓库也一样（ADR-0031）。
            Some(origin) if origin.index.is_some() => None,
            Some(origin) => {
                index.find(&SourceRef::parse(&origin.repo, &Languages::default()).ok()?)
            }
            None => {
                let bundled = self.bundled.read().expect("插件表锁中毒");
                let id = &record.id;
                let by_id = |p: &&IndexListed| p.manifest.id == *id;
                bundled
                    .contains(id)
                    .then(|| index.plugins.iter().find(by_id))?
            }
        }
    }

    /// 能升级的插件的记录。随核心带的系统插件随核心升级，接口升不了；来源和商店装的照常升。
    pub(super) fn upgradable_record(
        &self,
        id: &PluginId,
        langs: &Languages,
    ) -> Result<InstalledRecord, InstallError> {
        if self.is_bundled_system(id) {
            return Err(InstallError::Unsupported(crate::l10n::text(
                langs,
                "plugin-settings-upgrade-system-app",
                &[],
            )));
        }
        self.store
            .load(id)?
            .ok_or_else(|| InstallError::not_installed(langs, id))
    }

    /// 能升到的版本的插件包。没有新版本时是 `not_found`。
    pub(super) async fn latest_package(
        &self,
        record: &InstalledRecord,
    ) -> Result<PluginPackage, InstallError> {
        let id = &record.id;
        let langs = self.owner_languages();
        let none = || {
            InstallError::NotFound(crate::l10n::text(
                &langs,
                "plugin-settings-upgrade-none",
                &[("id", id.as_str().into())],
            ))
        };
        if pinned(record) {
            return Err(none());
        }
        // 主人在等结果：不等缓存过期。这次没取到时上次的索引说不清有没有新版本，如实报没取到。
        let (index, problem) = self.refreshed_official_index(true, &langs).await;
        let none_or_unknown = || {
            problem
                .clone()
                .map_or_else(none, |problem| index_unavailable(problem, &langs))
        };
        if let Some(listed) = self.official_entry(&index, record) {
            if !newer(&listed.manifest.version, &record.version) {
                return Err(none_or_unknown());
            }
            return self.official_package(listed).await;
        }
        let Some(origin) = &record.origin else {
            if self.expects_official(record) {
                return Err(none_or_unknown());
            }
            return Err(InstallError::NotFound(crate::l10n::text(
                &langs,
                "plugin-settings-upgrade-no-origin",
                &[("id", id.as_str().into())],
            )));
        };
        if let Some(source) = &origin.index {
            let package = self.fetch_source(source).await?;
            if !newer(&package.manifest.version, &record.version) {
                return Err(none());
            }
            return Ok(package);
        }
        // 官方索引不再收录时不改从 GitHub 升级：那样信任级别就悄悄降了。
        if origin.trust == Trust::Official {
            return Err(none_or_unknown());
        }
        let source = SourceRef {
            wanted: Wanted::Latest,
            ..SourceRef::parse(&origin.repo, &langs)?
        };
        let latest = github_source::resolve(&self.github, &source, &langs).await?;
        let package = github_source::fetch(&self.github, &latest, &langs).await?;
        if !newer(&package.manifest.version, &record.version) {
            return Err(none());
        }
        Ok(package)
    }

    /// 主人主动选的版本（ADR-0031）：`id` 不能变。可以比装着的旧，也可以换来源，预览里醒目提示。
    pub(super) fn check_same_plugin(
        package: &PluginPackage,
        record: &InstalledRecord,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let manifest = &package.manifest;
        if manifest.id != record.id {
            return Err(InstallError::Invalid(crate::l10n::text(
                langs,
                "plugin-settings-upgrade-id-changed",
                &[
                    ("package", manifest.id.to_string().into()),
                    ("record", record.id.to_string().into()),
                ],
            )));
        }
        Ok(())
    }
}
