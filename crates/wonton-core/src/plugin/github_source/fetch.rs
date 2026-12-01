//! 按提交取插件包：先取 compose，再取它引用的文件。按 tag 取的，清单的版本要和 tag 一致。

use super::super::github::GitHub;
use super::super::install_error::InstallError;
use super::super::languages::Languages;
use super::super::package::PluginPackage;
use super::super::package_files::{COMPOSE_FILE, MAX_FILE_BYTES, PackageFiles};
use super::origin::Origin;
use super::parse::SourceRef;
use super::release::version_of;
use super::resolve::github_error;

/// 按提交取插件包：先取 compose，再取它引用的文件。按 tag 取的，清单的版本要和 tag 一致。
pub async fn fetch(
    github: &GitHub,
    origin: &Origin,
    langs: &Languages,
) -> Result<PluginPackage, InstallError> {
    let source = source_ref(origin)?;
    let repo = &source.repo;
    let prefix = source
        .subdir
        .as_ref()
        .map(|subdir| format!("{subdir}/"))
        .unwrap_or_default();
    let get = |path: String| {
        let full = format!("{prefix}{path}");
        async move {
            github
                .file(repo, &origin.commit, &full, MAX_FILE_BYTES, langs)
                .await
                .map_err(github_error)
        }
    };
    let compose = get(COMPOSE_FILE.to_owned()).await?;
    let compose = String::from_utf8(compose).map_err(|_| {
        InstallError::Invalid(crate::l10n::text(
            langs,
            "plugin-settings-upgrade-compose-not-utf8",
            &[("file", COMPOSE_FILE.into())],
        ))
    })?;
    let mut files = PackageFiles::new();
    let optional = PluginPackage::optional_files(&compose, langs)?;
    for path in PluginPackage::referenced_files(&compose, langs)? {
        let data = match get(path.clone()).await {
            Err(InstallError::NotFound(_)) if optional.contains(&path) => continue,
            result => result?,
        };
        files.insert(path, data);
    }
    let mut package = PluginPackage::with_files(&compose, files, langs)?;
    if let Some(root) = package.static_root() {
        let mut found = super::super::package::static_files::StaticFiles::new();
        let dir = format!("{prefix}{root}");
        for rel in github
            .tree(repo, &origin.commit, &dir, langs)
            .await
            .map_err(github_error)?
        {
            let path = format!("{dir}/{rel}");
            let data = github
                .file(
                    repo,
                    &origin.commit,
                    &path,
                    super::super::package::static_files::MAX_FILE_BYTES,
                    langs,
                )
                .await
                .map_err(github_error)?;
            found.insert(rel, data);
        }
        package = package.with_static(found, langs)?;
    }
    if let Some(tag) = &origin.tag {
        let version = &package.manifest.version;
        if version_of(tag, source.tag_prefix()) != Some(version.as_str()) {
            return Err(InstallError::Invalid(crate::l10n::text(
                langs,
                "plugin-settings-github-tag-version-mismatch",
                &[
                    ("tag", tag.as_str().into()),
                    ("version", version.as_str().into()),
                ],
            )));
        }
    }
    package.origin = Some(origin.clone());
    Ok(package)
}

fn source_ref(origin: &Origin) -> Result<SourceRef, InstallError> {
    SourceRef::parse(&origin.repo, &Languages::default())
}
