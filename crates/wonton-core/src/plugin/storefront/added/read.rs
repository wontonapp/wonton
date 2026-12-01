//! 去来源读内容：插件仓库的清单和图标，或者一个索引。

use std::collections::HashMap;

use futures_util::StreamExt;
use wonton_protocol::StoreFailure;

use super::super::super::gallery::IconSource;
use super::super::super::github::{GitHub, GitHubError};
use super::super::super::github_source::{self, github_error};
use super::super::super::index_location::IndexLocation;
use super::super::super::install_error::InstallError;
use super::super::super::package_files::normalize;
use super::super::MAX_INDEX_BYTES;
use super::super::index::{Files, Index, Listed};
use super::entry::Contents;
use super::target::Target;
use crate::l10n;
use crate::plugin::languages::Languages;

/// 同时读索引里这么多个插件的图标。
const PARALLEL_ICONS: usize = 8;

pub(super) async fn read(
    github: &GitHub,
    target: &Target,
    langs: &Languages,
) -> Result<Contents, InstallError> {
    match target {
        Target::Repo(source) => {
            let origin = github_source::resolve(github, source, langs).await?;
            let package = github_source::fetch(github, &origin, langs).await?;
            Ok(Contents::Repo {
                icon: IconSource::of(&package),
                manifest: Box::new(package.manifest),
            })
        }
        Target::Index(location) => {
            let index = read_index(github, location, langs).await?;
            let icons = read_icons(github, location, &index, langs).await;
            Ok(Contents::Index {
                index: Box::new(index),
                icons,
            })
        }
    }
}

pub(super) async fn read_index(
    github: &GitHub,
    location: &IndexLocation,
    langs: &Languages,
) -> Result<Index, InstallError> {
    let json = location
        .read_index(github, MAX_INDEX_BYTES, langs)
        .await
        .map_err(|e| match e {
            // 仓库和地址都没错，只是没有索引：和连不上分开。
            GitHubError::NotFound(_) => InstallError::NotFound(l10n::text(
                langs,
                "plugin-settings-store-source-index-missing",
                &[("provider", location.provider().into())],
            )),
            other => github_error(other),
        })?;
    Index::parse(&json, langs).map_err(|e| {
        InstallError::Invalid(l10n::text(
            langs,
            "plugin-settings-store-source-not-an-index",
            &[
                ("address", location.address().into()),
                ("error", e.to_string().into()),
            ],
        ))
    })
}

/// 列表上的图标。取不到时没有图标，不影响列表。
async fn read_icons(
    github: &GitHub,
    location: &IndexLocation,
    index: &Index,
    langs: &Languages,
) -> HashMap<String, IconSource> {
    let files = Files::Third {
        location: location.clone(),
        github: github.clone(),
    };
    let mut icons = HashMap::new();
    // 要交给 `tokio::spawn`，这里的 future 不能借用 `index`：借用的闭包过不了 `Send` 的高阶生命周期检查。
    let mut reads = futures_util::stream::iter(index.plugins.clone())
        .map(move |listed| {
            let files = files.clone();
            let langs = langs.clone();
            async move { read_icon(&files, &listed, &langs).await }
        })
        .buffer_unordered(PARALLEL_ICONS);
    while let Some(read) = reads.next().await {
        icons.extend(read);
    }
    icons
}

async fn read_icon(
    files: &Files,
    listed: &Listed,
    langs: &Languages,
) -> Option<(String, IconSource)> {
    let path = normalize(listed.manifest.icon.as_deref()?).ok()?;
    match files.file(listed, &path, langs).await {
        Ok(data) => {
            let icon = IconSource::from_file(&path, data)?;
            Some((listed.manifest.id.to_string(), icon))
        }
        Err(e) => {
            tracing::info!(source = %listed.entry.source, error = %e, "索引里的图标取不到");
            None
        }
    }
}

/// 给 App 看的原因，详细的写在 `details` 里。
pub(super) fn store_failure(e: &InstallError) -> StoreFailure {
    match e {
        InstallError::SourceUnavailable(_) => StoreFailure::Unreachable,
        InstallError::Invalid(_) => StoreFailure::InvalidIndex,
        _ => StoreFailure::Upstream,
    }
}
