//! `sources.json` 的格式，和它的读写。

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use super::super::super::github::GitHub;
use super::super::super::install_error::InstallError;
use super::super::super::store::{create_private_dir, read_json, write_json};
use super::super::Section;
use super::AddedSources;
use super::entry::Source;
use crate::l10n;
use crate::plugin::languages::Languages;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Saved {
    pub(super) address: String,
    pub(super) kind: SavedKind,
    pub(super) added_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum SavedKind {
    Repo,
    Index,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct SourcesFile {
    sources: Vec<Saved>,
}

impl AddedSources {
    pub fn load(github: GitHub, path: PathBuf) -> Self {
        let (saved, unreadable) = match read_json::<SourcesFile>(&path) {
            Ok(file) => (file.unwrap_or_default().sources, None),
            Err(error) => {
                tracing::error!(%error, "添加的来源读不了");
                (Vec::new(), Some(error.to_string()))
            }
        };
        let sources = saved
            .into_iter()
            .map(|saved| Source {
                saved,
                section: Section::default(),
                reading: false,
            })
            .collect();
        Self {
            github,
            path,
            sources: Mutex::new(sources),
            unreadable,
        }
    }

    pub(super) fn sources(&self) -> MutexGuard<'_, Vec<Source>> {
        self.sources.lock().expect("添加的来源锁中毒")
    }

    pub(super) fn save(&self, sources: &[Source], langs: &Languages) -> Result<(), InstallError> {
        let file = SourcesFile {
            sources: sources.iter().map(|s| s.saved.clone()).collect(),
        };
        self.path
            .parent()
            .map_or(Ok(()), create_private_dir)
            .and_then(|()| write_json(&self.path, &file))
            .map_err(|e| {
                InstallError::Storage(l10n::text(
                    langs,
                    "plugin-settings-store-source-save-failed",
                    &[("error", e.to_string().into())],
                ))
            })
    }
}
