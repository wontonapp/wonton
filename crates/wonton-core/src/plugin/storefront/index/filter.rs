use super::super::super::github::is_commit_id;
use super::super::super::github_source::{Origin, SourceRef, Trust, Wanted};
use super::super::super::languages::Languages;
use super::super::super::package::PluginPackage;
use super::super::super::package_files::{COMPOSE_FILE, sha256_hex};
use super::types::{Index, IndexEntry, Listed};

impl Listed {
    /// 给主人看的提供方，如 `github.com/owner/repo`：子目录不影响。
    pub fn provider(&self) -> String {
        format!("github.com/{}", self.repo)
    }

    /// 装的就是索引里的这个版本。
    pub fn origin(&self) -> Origin {
        Origin {
            repo: self.entry.source.clone(),
            tag: Some(format!("v{}", self.entry.version)),
            commit: self.entry.commit.clone(),
            trust: Trust::Official,
            index: None,
        }
    }

    /// 来源要的是不是索引里的这个版本：不带版本、tag 是 `v<索引里的版本>`、或者就是索引里的提交。
    pub fn matches(&self, source: &SourceRef) -> bool {
        source.repo == self.repo
            && source.subdir == self.subdir
            && match &source.wanted {
                Wanted::Latest => true,
                Wanted::Tag(tag) => tag.strip_prefix('v') == Some(self.entry.version.as_str()),
                Wanted::Commit(commit) => commit == &self.entry.commit,
            }
    }
}

/// 一项要来源合法、提交是 40 位、compose 和 `files` 里记的一致、清单读得懂，来源和插件 ID 都不和前面的重复。
pub(super) fn check(
    entry: IndexEntry,
    before: &[Listed],
    langs: &Languages,
) -> Result<Listed, String> {
    let text = |id: &str, args: &[(&str, wonton_l10n::Arg<'_>)]| crate::l10n::text(langs, id, args);
    let source = SourceRef::parse(&entry.source, langs).map_err(|e| e.to_string())?;
    if source.wanted != Wanted::Latest {
        return Err(text("plugin-settings-store-index-source-with-version", &[]));
    }
    if !is_commit_id(&entry.commit) {
        return Err(text("plugin-settings-store-index-commit-length", &[]));
    }
    if entry.files.get(COMPOSE_FILE) != Some(&sha256_hex(entry.compose.as_bytes())) {
        return Err(text(
            "plugin-settings-store-index-compose-digest",
            &[("file", COMPOSE_FILE.into())],
        ));
    }
    let manifest = PluginPackage::manifest_of(&entry.compose, langs).map_err(|e| e.to_string())?;
    // 旧索引没有这几项，读得懂；写了就要和清单一致，对不上说明索引过时或被手改过。
    for (field, listed, written) in [
        ("license", &entry.license, &manifest.license),
        ("license_url", &entry.license_url, &manifest.license_url),
    ] {
        if listed
            .as_ref()
            .is_some_and(|listed| Some(listed) != written.as_ref())
        {
            return Err(text(
                "plugin-settings-store-index-license-mismatch",
                &[
                    ("field", field.into()),
                    ("index", listed.as_deref().unwrap_or("").into()),
                    ("manifest", written.as_deref().unwrap_or("").into()),
                ],
            ));
        }
    }
    if manifest.version != entry.version {
        return Err(text(
            "plugin-settings-store-index-version-mismatch",
            &[
                ("version", entry.version.as_str().into()),
                ("manifest", manifest.version.as_str().into()),
            ],
        ));
    }
    if before
        .iter()
        .any(|p| p.repo == source.repo && p.subdir == source.subdir)
    {
        return Err(text("plugin-settings-store-index-source-duplicate", &[]));
    }
    if before.iter().any(|p| p.manifest.id == manifest.id) {
        return Err(text(
            "plugin-settings-store-index-id-duplicate",
            &[("id", manifest.id.to_string().into())],
        ));
    }
    Ok(Listed {
        entry,
        repo: source.repo,
        subdir: source.subdir,
        manifest,
    })
}

impl Index {
    pub fn find(&self, source: &SourceRef) -> Option<&Listed> {
        self.plugins
            .iter()
            .find(|p| p.repo == source.repo && p.subdir == source.subdir)
    }
}
