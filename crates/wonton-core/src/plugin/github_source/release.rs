//! 把来源解析成提交的版本 tag：只认不带预发布后缀的 `v<语义化版本>`，带子目录时只看 `<前缀>/...`。

use super::super::github::Tag;

/// 版本号最大的正式版本 tag。带子目录时只看 `<前缀>/v<语义化版本>`。
pub fn latest(tags: Vec<Tag>, prefix: Option<&str>) -> Option<Tag> {
    tags.into_iter()
        .filter_map(|tag| Some((release_version(&tag.name, prefix)?, tag)))
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, tag)| tag)
}

/// tag 里的版本号（不含 `v` 和子目录前缀）。带子目录时 tag 必须写成 `<前缀>/v<版本>`。
pub fn version_of<'a>(tag: &'a str, prefix: Option<&str>) -> Option<&'a str> {
    match prefix {
        Some(prefix) => tag.strip_prefix(prefix)?.strip_prefix("/v"),
        None => tag.strip_prefix('v'),
    }
}

/// `v<语义化版本>`、不带预发布后缀的 tag 的版本号。
fn release_version(tag: &str, prefix: Option<&str>) -> Option<semver::Version> {
    let version = semver::Version::parse(version_of(tag, prefix)?).ok()?;
    version.pre.is_empty().then_some(version)
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod release_tests;
