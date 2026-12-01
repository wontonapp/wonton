//! 列表面和索引里的单项。

use super::super::super::github_source;
use super::super::super::index_location::IndexLocation;
use super::super::super::install_error::InstallError;
use super::super::super::package::PluginPackage;
use super::super::index::{Files, Listed};
use super::AddedSources;
use super::AddedView;
use super::read::read_index;
use super::view::view;
use crate::l10n;
use crate::plugin::languages::Languages;

impl AddedSources {
    pub fn views(&self) -> Vec<AddedView> {
        self.sources().iter().map(view).collect()
    }

    /// 这个索引还在“我添加的”里。
    pub fn has_index(&self, location: &IndexLocation) -> bool {
        let address = location.address();
        self.sources().iter().any(|s| s.saved.address == address)
    }

    /// 索引里这个插件的最新一项。
    pub async fn listed_in(
        &self,
        location: &IndexLocation,
        id: &str,
        langs: &Languages,
    ) -> Result<Listed, InstallError> {
        let index = read_index(&self.github, location, langs).await?;
        index
            .plugins
            .into_iter()
            .find(|p| p.manifest.id.to_string() == id)
            .ok_or_else(|| {
                InstallError::NotFound(l10n::text(
                    langs,
                    "plugin-settings-store-source-plugin-missing",
                    &[("provider", location.provider().into()), ("id", id.into())],
                ))
            })
    }

    /// 索引里这个插件的插件包，文件按索引核对。信任级别和官方的不同，来源写的是这个索引。
    pub async fn package_in(
        &self,
        location: &IndexLocation,
        id: &str,
        langs: &Languages,
    ) -> Result<PluginPackage, InstallError> {
        let listed = self.listed_in(location, id, langs).await?;
        let files = Files::Third {
            location: location.clone(),
            github: self.github.clone(),
        };
        let mut package = files.package(&listed, langs).await?;
        let mut origin = listed.origin();
        origin.trust = github_source::Trust::Community;
        origin.index = Some(location.item_source(id));
        package.origin = Some(origin);
        Ok(package)
    }
}
