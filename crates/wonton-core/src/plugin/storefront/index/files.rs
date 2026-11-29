use std::path::{Path, PathBuf};

use super::super::super::github::{GitHub, Repo};
use super::super::super::github_source::github_error;
use super::super::super::index_location::IndexLocation;
use super::super::super::install_error::InstallError;
use super::super::super::languages::Languages;
use super::super::super::package::PluginPackage;
use super::super::super::package_files::{MAX_FILE_BYTES, PackageFiles, sha256_hex};
use super::types::Listed;

/// 索引和插件包的文件从哪里取。
#[derive(Debug, Clone)]
pub enum Files {
    /// 本地的索引目录：`index.json` 和 `blobs/<sha256>`。
    Dir(PathBuf),
    /// 按提交从 GitHub 取。
    GitHub(GitHub),
    /// 第三方索引：先取它旁边的 `blobs/<sha256>`，取不到再按提交从 GitHub 取（ADR-0031）。
    Third {
        location: IndexLocation,
        github: GitHub,
    },
}

impl Files {
    /// 插件包里的一个文件，按索引记的 sha256 核对。
    pub async fn file(
        &self,
        listed: &Listed,
        path: &str,
        langs: &Languages,
    ) -> Result<Vec<u8>, InstallError> {
        let sha256 = listed.entry.files.get(path).ok_or_else(|| {
            InstallError::Invalid(crate::l10n::text(
                langs,
                "plugin-settings-store-index-file-missing",
                &[
                    ("source", listed.entry.source.as_str().into()),
                    ("path", path.into()),
                ],
            ))
        })?;
        self.verified(
            &listed.repo,
            listed.subdir.as_deref(),
            &listed.entry.commit,
            path,
            sha256,
            langs,
        )
        .await
    }

    /// 仓库在某个提交里的一个文件，按索引记的 sha256 核对。
    pub async fn verified(
        &self,
        repo: &Repo,
        subdir: Option<&str>,
        commit: &str,
        path: &str,
        sha256: &str,
        langs: &Languages,
    ) -> Result<Vec<u8>, InstallError> {
        self.verified_with(repo, subdir, commit, path, sha256, MAX_FILE_BYTES, langs)
            .await
    }

    /// 同 [`Self::verified`]，单个文件的上限由调用方给（静态网页的文件比引用文件大，ADR-0080）。
    #[allow(clippy::too_many_arguments)]
    pub async fn verified_with(
        &self,
        repo: &Repo,
        subdir: Option<&str>,
        commit: &str,
        path: &str,
        sha256: &str,
        max: u64,
        langs: &Languages,
    ) -> Result<Vec<u8>, InstallError> {
        let full = subdir.map_or_else(|| path.to_owned(), |subdir| format!("{subdir}/{path}"));
        let data = match self {
            Self::Dir(dir) => read_blob(dir, sha256, langs)?,
            Self::GitHub(github) => github
                .file(repo, commit, &full, max, langs)
                .await
                .map_err(github_error)?,
            Self::Third { location, github } => {
                let blob = format!("blobs/{sha256}");
                match location.read(github, &blob, max, langs).await {
                    Ok(data) => data,
                    Err(_) => github
                        .file(repo, commit, &full, max, langs)
                        .await
                        .map_err(github_error)?,
                }
            }
        };
        if sha256_hex(&data) != sha256 {
            return Err(InstallError::Invalid(crate::l10n::text(
                langs,
                "plugin-settings-store-index-file-digest",
                &[("repo", repo.to_string().into()), ("path", path.into())],
            )));
        }
        Ok(data)
    }

    /// 索引里这一项的插件包：compose 用索引里的，引用的文件逐个取来核对。
    pub async fn package(
        &self,
        listed: &Listed,
        langs: &Languages,
    ) -> Result<PluginPackage, InstallError> {
        let compose = &listed.entry.compose;
        let mut files = PackageFiles::new();
        let optional = PluginPackage::optional_files(compose, langs)?;
        for path in PluginPackage::referenced_files(compose, langs)? {
            if optional.contains(&path) && !listed.entry.files.contains_key(&path) {
                continue;
            }
            let data = self.file(listed, &path, langs).await?;
            files.insert(path, data);
        }
        let mut package = PluginPackage::with_files(compose, files, langs)?;
        if let Some(root) = package.static_root() {
            let prefix = format!("{root}/");
            let mut found = super::super::super::package::static_files::StaticFiles::new();
            for (path, sha256) in &listed.entry.files {
                let Some(rel) = path.strip_prefix(&prefix) else {
                    continue;
                };
                let data = self
                    .verified_with(
                        &listed.repo,
                        listed.subdir.as_deref(),
                        &listed.entry.commit,
                        path,
                        sha256,
                        super::super::super::package::static_files::MAX_FILE_BYTES,
                        langs,
                    )
                    .await?;
                found.insert(rel.to_owned(), data);
            }
            package = package.with_static(found, langs)?;
        }
        package.origin = Some(listed.origin());
        Ok(package)
    }
}

fn read_blob(dir: &Path, sha256: &str, langs: &Languages) -> Result<Vec<u8>, InstallError> {
    // sha256 来自索引：只收 64 位十六进制，拼进路径前先确认，免得 `../` 跑出目录。
    if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(InstallError::Invalid(crate::l10n::text(
            langs,
            "plugin-settings-store-index-blob-invalid-sha",
            &[("sha256", sha256.into())],
        )));
    }
    let path = dir.join("blobs").join(sha256);
    std::fs::read(&path).map_err(|e| {
        InstallError::NotFound(crate::l10n::text(
            langs,
            "plugin-settings-store-index-blob-missing",
            &[
                ("path", path.display().to_string().into()),
                ("error", e.to_string().into()),
            ],
        ))
    })
}
