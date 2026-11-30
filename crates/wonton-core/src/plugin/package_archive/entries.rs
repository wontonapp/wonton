//! 按压缩包里的顺序列出每一项和它的种类，不解压。

use super::super::languages::Languages;
use super::super::package_files::normalize;
use super::Archive;
use super::open::{Format, open_zip};
use crate::l10n::text;

/// 压缩包里最多这么多项。
pub(super) const MAX_ENTRIES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Kind {
    File,
    Dir,
    /// 软链接、硬链接、设备等：被引用时拒绝，没被引用时和插件包无关。
    Other(String),
}

impl Archive {
    /// 每一项的路径（规范化后）和种类，按压缩包里的顺序。路径不合法的（如 `../x`）不可能被引用，不列出。
    pub(super) fn entries(&self, langs: &Languages) -> Result<Vec<(String, Kind)>, String> {
        let mut entries = Vec::new();
        let mut add = |raw: String, kind: Kind| {
            if entries.len() >= MAX_ENTRIES {
                // 这条没有对应的消息 ID，不按语言写。
                return Err(format!("the archive holds more than {MAX_ENTRIES} entries"));
            }
            if let Ok(path) = normalize(&raw) {
                entries.push((path, kind));
            }
            Ok(())
        };
        match &self.format {
            Format::Tar(tar) => {
                let mut archive = tar::Archive::new(tar.as_slice());
                let read = archive.entries().map_err(|e| {
                    text(
                        langs,
                        "plugin-install-arch-not-tar",
                        &[("error", e.to_string().into())],
                    )
                })?;
                for entry in read {
                    let entry = entry.map_err(|e| {
                        text(
                            langs,
                            "plugin-install-arch-read-failed",
                            &[("error", e.to_string().into())],
                        )
                    })?;
                    let raw = entry
                        .path()
                        .map_err(|e| {
                            text(
                                langs,
                                "plugin-install-arch-path-invalid",
                                &[("error", e.to_string().into())],
                            )
                        })?
                        .to_string_lossy()
                        .into_owned();
                    add(raw, tar_kind(entry.header().entry_type()))?;
                }
            }
            Format::Zip(zip) => {
                let mut archive = open_zip(zip, langs)?;
                for index in 0..archive.len() {
                    // 只看目录，不解压：没被引用的项压缩方式不支持、加了密都不要紧。
                    let entry = archive.by_index_raw(index).map_err(|e| {
                        text(
                            langs,
                            "plugin-install-arch-zip-read-failed",
                            &[("error", e.to_string().into())],
                        )
                    })?;
                    let kind = if entry.is_dir() {
                        Kind::Dir
                    } else if entry.is_symlink() {
                        Kind::Other(text(langs, "plugin-install-arch-symlink", &[]))
                    } else {
                        Kind::File
                    };
                    let name = entry
                        .name()
                        .map_err(|e| {
                            text(
                                langs,
                                "plugin-install-arch-zip-path-invalid",
                                &[("error", e.to_string().into())],
                            )
                        })?
                        .into_owned();
                    add(name, kind)?;
                }
            }
        }
        Ok(entries)
    }
}

pub(super) fn tar_kind(kind: tar::EntryType) -> Kind {
    match kind {
        tar::EntryType::Regular | tar::EntryType::Continuous => Kind::File,
        tar::EntryType::Directory => Kind::Dir,
        other => Kind::Other(format!("{other:?}")),
    }
}
