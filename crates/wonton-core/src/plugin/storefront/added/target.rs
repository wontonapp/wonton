//! 主人填的地址说的是什么：一个插件仓库，还是一个索引。

use super::super::super::github::GitHubError;
use super::super::super::github_source::{SourceRef, Wanted, github_error};
use super::super::super::index_location::IndexLocation;
use super::super::super::install_error::InstallError;
use super::super::super::package_files::COMPOSE_FILE;
use super::super::super::source_address::Address;
use super::super::Index;
use super::super::MAX_INDEX_BYTES;
use super::AddedSources;
use super::saved::{Saved, SavedKind};
use crate::l10n;
use crate::plugin::languages::Languages;

/// 主人填的地址说的是什么。
pub(super) enum Target {
    Repo(SourceRef),
    Index(IndexLocation),
}

impl Target {
    pub(super) fn of(saved: &Saved, langs: &Languages) -> Result<Self, InstallError> {
        match saved.kind {
            SavedKind::Repo => SourceRef::parse(&saved.address, langs).map(Self::Repo),
            SavedKind::Index => IndexLocation::parse(&saved.address, langs).map(Self::Index),
        }
    }

    pub(super) fn address(&self) -> String {
        match self {
            Self::Repo(source) => source.text(),
            Self::Index(location) => location.address(),
        }
    }

    pub(super) fn kind(&self) -> SavedKind {
        match self {
            Self::Repo(_) => SavedKind::Repo,
            Self::Index(_) => SavedKind::Index,
        }
    }
}

impl AddedSources {
    /// 地址 → 插件仓库或索引。仓库不带版本时看默认分支的根目录：有 compose 是插件，有 `index.json` 是索引。
    pub(super) async fn target(
        &self,
        address: Address,
        official: &Index,
        langs: &Languages,
    ) -> Result<Target, InstallError> {
        let source = match address {
            Address::Url(url) => {
                return IndexLocation::parse(url.as_str(), langs).map(Target::Index);
            }
            Address::Repo(source) => source,
        };
        if source.wanted != Wanted::Latest {
            return Ok(Target::Repo(source));
        }
        if official.find(&source).is_some() {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-settings-store-source-in-official",
                &[("repo", source.repo.to_string().into())],
            )));
        }
        let at_head = |path: String| {
            let github = self.github.clone();
            let repo = source.repo.clone();
            let langs = langs.clone();
            async move {
                github
                    .file(&repo, "HEAD", &path, MAX_INDEX_BYTES, &langs)
                    .await
            }
        };
        let dir = source
            .subdir
            .as_ref()
            .map_or(String::new(), |s| format!("{s}/"));
        match at_head(format!("{dir}{COMPOSE_FILE}")).await {
            Ok(_) => return Ok(Target::Repo(source)),
            Err(GitHubError::NotFound(_)) => {}
            Err(e) => return Err(github_error(e)),
        }
        match at_head(format!("{dir}{}", super::super::INDEX_FILE)).await {
            Ok(_) => Ok(Target::Index(IndexLocation::Repo {
                repo: source.repo,
                subdir: source.subdir,
            })),
            Err(GitHubError::NotFound(_)) => Err(InstallError::Invalid(l10n::text(
                langs,
                "plugin-settings-store-source-neither",
                &[
                    ("repo", source.repo.to_string().into()),
                    ("compose", COMPOSE_FILE.into()),
                    ("index", super::super::INDEX_FILE.into()),
                ],
            ))),
            Err(e) => Err(github_error(e)),
        }
    }
}
