//! 添加和删除来源。

use super::super::super::install_error::InstallError;
use super::super::super::manager::now_secs;
use super::super::super::source_address::Address;
use super::super::Index;
use super::super::Section;
use super::AddedSources;
use super::AddedView;
use super::entry::Source;
use super::read::read;
use super::saved::Saved;
use super::view::view;
use crate::l10n;
use crate::plugin::languages::Languages;

const MAX_SOURCES: usize = 50;

impl AddedSources {
    /// 添加：能读到才写下来。`official` 是官方索引：里面的仓库不带版本时不用添加。
    pub async fn add(
        &self,
        address: &str,
        official: &Index,
        langs: &Languages,
    ) -> Result<AddedView, InstallError> {
        if let Some(why) = &self.unreadable {
            return Err(InstallError::Storage(l10n::text(
                langs,
                "plugin-settings-store-source-unreadable",
                &[("why", why.as_str().into())],
            )));
        }
        let target = self
            .target(Address::parse(address, langs)?, official, langs)
            .await?;
        let address = target.address();
        self.check_room(&address, langs)?;
        let contents = read(&self.github, &target, langs).await?;
        let added = {
            let mut sources = self.sources();
            if sources.iter().any(|s| s.saved.address == address) {
                return Err(already_added(langs, &address));
            }
            let saved = Saved {
                address,
                kind: target.kind(),
                added_at_ms: now_secs() * 1000,
            };
            let mut section = Section::default();
            section.succeeded(contents, None);
            sources.push(Source {
                saved,
                section,
                reading: false,
            });
            if let Err(e) = self.save(&sources, langs) {
                sources.pop();
                return Err(e);
            }
            view(sources.last().expect("刚加进去"))
        };
        Ok(added)
    }

    /// 删除只影响发现：记录里的 `origin` 自带来处，已安装的插件照常运行。
    pub fn remove(&self, address: &str, langs: &Languages) -> Result<(), InstallError> {
        let mut sources = self.sources();
        let Some(at) = sources.iter().position(|s| s.saved.address == address) else {
            return Err(InstallError::NotFound(l10n::text(
                langs,
                "plugin-settings-store-source-not-added",
                &[("address", address.into())],
            )));
        };
        let removed = sources.remove(at);
        if let Err(e) = self.save(&sources, langs) {
            sources.insert(at, removed);
            return Err(e);
        }
        Ok(())
    }

    fn check_room(&self, address: &str, langs: &Languages) -> Result<(), InstallError> {
        let sources = self.sources();
        if sources.iter().any(|s| s.saved.address == address) {
            return Err(already_added(langs, address));
        }
        if sources.len() >= MAX_SOURCES {
            return Err(InstallError::Invalid(l10n::text(
                langs,
                "plugin-settings-store-source-limit",
                &[("max", MAX_SOURCES.to_string().into())],
            )));
        }
        Ok(())
    }
}

fn already_added(langs: &Languages, address: &str) -> InstallError {
    InstallError::Conflict(l10n::text(
        langs,
        "plugin-settings-store-source-already-added",
        &[("address", address.into())],
    ))
}
