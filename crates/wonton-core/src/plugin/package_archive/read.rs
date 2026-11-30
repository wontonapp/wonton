//! 读被引用的文件，tar 和 zip 各一遍。

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

use super::super::languages::Languages;
use super::super::package_files::{MAX_FILE_BYTES, PackageFiles, normalize};
use super::Archive;
use super::entries::{Kind, tar_kind};
use super::open::{Format, open_zip};
use crate::l10n::text;

impl Archive {
    /// 读 `root` 下的 `wanted`，路径相对 `root`。没有的文件不报错，由 [`super::super::package::PluginPackage`] 按引用它的字段报。
    pub fn read(
        &self,
        root: &str,
        wanted: &[String],
        langs: &Languages,
    ) -> Result<PackageFiles, String> {
        let wanted: BTreeMap<String, String> = wanted
            .iter()
            .map(|path| (format!("{root}{path}"), path.clone()))
            .collect();
        self.read_wanted(&wanted, MAX_FILE_BYTES, langs)
    }

    /// `prefix`（带结尾的 `/`）下的全部文件，路径相对 `prefix`：静态网页的目录（ADR-0080）。目录项不算文件；
    /// 软链接这类不是普通文件的项报错。
    pub fn read_tree(
        &self,
        prefix: &str,
        max: u64,
        langs: &Languages,
    ) -> Result<PackageFiles, String> {
        let mut wanted = BTreeMap::new();
        for (path, kind) in self.entries(langs)? {
            let Some(rel) = path.strip_prefix(prefix) else {
                continue;
            };
            match kind {
                Kind::File => {
                    wanted.insert(path.clone(), rel.to_owned());
                }
                Kind::Other(what) => {
                    return Err(text(
                        langs,
                        "plugin-install-arch-not-regular",
                        &[("rel", rel.into()), ("what", what.into())],
                    ));
                }
                Kind::Dir => {}
            }
        }
        self.read_wanted(&wanted, max, langs)
    }

    fn read_wanted(
        &self,
        wanted: &BTreeMap<String, String>,
        max: u64,
        langs: &Languages,
    ) -> Result<PackageFiles, String> {
        let mut seen = BTreeSet::new();
        for (path, kind) in self.entries(langs)? {
            let Some(rel) = wanted.get(&path) else {
                continue;
            };
            if let Kind::Other(what) = &kind {
                return Err(text(
                    langs,
                    "plugin-install-arch-not-regular",
                    &[("rel", rel.as_str().into()), ("what", what.into())],
                ));
            }
            // 同名的两项，不同的工具可能解出不同的那个：拒绝，主人核对摘要才有意义。
            if kind == Kind::File && !seen.insert(path.clone()) {
                return Err(text(
                    langs,
                    "plugin-install-arch-duplicate-file",
                    &[("rel", rel.as_str().into())],
                ));
            }
        }
        let mut files = PackageFiles::new();
        let mut keep = |path: &str, data: Vec<u8>| -> Result<(), String> {
            let rel = wanted.get(path).expect("only wanted files are read");
            if data.len() as u64 > max {
                return Err(format!("`{rel}` is over {} KiB", max >> 10));
            }
            files.insert(rel.clone(), data);
            Ok(())
        };
        match &self.format {
            Format::Tar(tar) => read_tar(tar, wanted, max, &mut keep, langs)?,
            Format::Zip(zip) => read_zip(zip, wanted, max, &mut keep, langs)?,
        }
        Ok(files)
    }
}

type Keep<'a> = &'a mut dyn FnMut(&str, Vec<u8>) -> Result<(), String>;

fn read_tar(
    tar: &[u8],
    wanted: &BTreeMap<String, String>,
    max: u64,
    keep: Keep<'_>,
    langs: &Languages,
) -> Result<(), String> {
    let mut archive = tar::Archive::new(tar);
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
        let Ok(path) = normalize(&raw) else { continue };
        if wanted.contains_key(&path) && tar_kind(entry.header().entry_type()) == Kind::File {
            let data = read_limited(entry, &path, max, langs)?;
            keep(&path, data)?;
        }
    }
    Ok(())
}

fn read_zip(
    zip: &[u8],
    wanted: &BTreeMap<String, String>,
    max: u64,
    keep: Keep<'_>,
    langs: &Languages,
) -> Result<(), String> {
    let mut archive = open_zip(zip, langs)?;
    for index in 0..archive.len() {
        let name = archive
            .by_index_raw(index)
            .map_err(|e| {
                text(
                    langs,
                    "plugin-install-arch-zip-read-failed",
                    &[("error", e.to_string().into())],
                )
            })?
            .name()
            .map_err(|e| {
                text(
                    langs,
                    "plugin-install-arch-zip-path-invalid",
                    &[("error", e.to_string().into())],
                )
            })?
            .into_owned();
        let Ok(path) = normalize(&name) else { continue };
        if !wanted.contains_key(&path) {
            continue;
        }
        let entry = archive.by_index(index).map_err(|e| {
            text(
                langs,
                "plugin-install-arch-extract-failed",
                &[
                    ("path", path.as_str().into()),
                    ("error", e.to_string().into()),
                ],
            )
        })?;
        if entry.is_file() {
            let data = read_limited(entry, &path, max, langs)?;
            keep(&path, data)?;
        }
    }
    Ok(())
}

fn read_limited(
    entry: impl Read,
    path: &str,
    max: u64,
    langs: &Languages,
) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    entry.take(max + 1).read_to_end(&mut data).map_err(|e| {
        text(
            langs,
            "plugin-install-arch-read-entry-failed",
            &[("path", path.into()), ("error", e.to_string().into())],
        )
    })?;
    Ok(data)
}
