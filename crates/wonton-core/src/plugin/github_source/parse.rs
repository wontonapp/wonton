//! 来源的写法和解析：`github:<owner>/<repo>[/<子目录>]`，可以带 `@<tag>` 或 `@<40 位提交号>`；
//! 不合格的名字、子目录、tag 按原因拒绝。

use super::super::github::{Repo, is_commit_id};
use super::super::install_error::InstallError;
use super::super::languages::Languages;

pub(super) const SCHEME: &str = "github:";
/// 第三方索引里的插件的来源的开头（ADR-0031）。
pub const INDEX_SCHEME: &str = "index+";

/// 来源里写的版本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// 最新的正式版本：版本号最大的、不带预发布后缀的 `v<语义化版本>` tag。
    Latest,
    Tag(String),
    Commit(String),
}

/// 主人或 App 给的来源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRef {
    pub repo: Repo,
    /// 仓库里的插件包目录，如 `agents/kimi-code`；插件包在根目录时为空。
    pub subdir: Option<String>,
    pub wanted: Wanted,
}

impl SourceRef {
    pub fn parse(text: &str, langs: &Languages) -> Result<Self, InstallError> {
        let invalid = |why: &str| {
            InstallError::Invalid(crate::l10n::text(
                langs,
                "plugin-settings-github-source-invalid",
                &[("text", text.into()), ("why", why.into())],
            ))
        };
        let rest = text.strip_prefix(SCHEME).ok_or_else(|| {
            invalid(&crate::l10n::text(
                langs,
                "plugin-settings-github-source-scheme",
                &[],
            ))
        })?;
        let (path, version) = match rest.split_once('@') {
            Some((path, version)) => (path, Some(version)),
            None => (rest, None),
        };
        let (owner, name) = path.split_once('/').ok_or_else(|| {
            invalid(&crate::l10n::text(
                langs,
                "plugin-settings-github-source-no-name",
                &[],
            ))
        })?;
        let (name, subdir) = match name.split_once('/') {
            Some((name, subdir)) => (name, Some(subdir.to_owned())),
            None => (name, None),
        };
        if !is_name(owner) || !is_name(name) {
            return Err(invalid(&crate::l10n::text(
                langs,
                "plugin-settings-github-source-name-chars",
                &[],
            )));
        }
        if let Some(subdir) = &subdir {
            check_subdir(subdir, langs).map_err(|why| invalid(&why))?;
        }
        let wanted = match version {
            None => Wanted::Latest,
            Some(v) if is_commit_id(v) => Wanted::Commit(v.to_owned()),
            Some(v) if is_tag(v) => Wanted::Tag(v.to_owned()),
            Some(_) => {
                return Err(invalid(&crate::l10n::text(
                    langs,
                    "plugin-settings-github-source-bad-tag",
                    &[],
                )));
            }
        };
        let repo = Repo {
            owner: owner.to_owned(),
            name: name.to_owned(),
        };
        Ok(Self {
            repo,
            subdir,
            wanted,
        })
    }
}

impl SourceRef {
    /// 来源字符串，[`Self::parse`] 能读回来。
    pub fn text(&self) -> String {
        let source = self.without_version();
        match &self.wanted {
            Wanted::Latest => source,
            Wanted::Tag(version) | Wanted::Commit(version) => format!("{source}@{version}"),
        }
    }

    /// 不带版本的来源，如 `github:owner/repo/agents/codex`。
    pub fn without_version(&self) -> String {
        match &self.subdir {
            Some(subdir) => format!("{SCHEME}{}/{subdir}", self.repo),
            None => format!("{SCHEME}{}", self.repo),
        }
    }

    /// 子目录对应的 tag 前缀：取最后一段（`agents/kimi-code` → `kimi-code`）。同一仓库里最后一段不能重复。
    pub fn tag_prefix(&self) -> Option<&str> {
        self.subdir.as_deref()?.rsplit('/').next()
    }
}

/// 仓库名和 owner：GitHub 只允许这些字符；不能是 `.`、`..`，免得拼进地址后变成别的路径。
fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 100
        && text != "."
        && text != ".."
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// 子目录总长上限。每段只允许仓库名允许的字符；空段、`.`、`..` 都拒绝，免得拼进地址后变成别的路径。
fn check_subdir(text: &str, langs: &Languages) -> Result<(), String> {
    let key = if text.is_empty() || text.split('/').any(str::is_empty) {
        "plugin-settings-github-source-subdir-empty"
    } else if text.len() > 200 {
        "plugin-settings-github-source-subdir-long"
    } else if text.split('/').any(|part| matches!(part, "." | "..")) {
        "plugin-settings-github-source-subdir-dot"
    } else if !text
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
    {
        "plugin-settings-github-source-subdir-chars"
    } else {
        return Ok(());
    };
    Err(crate::l10n::text(langs, key, &[]))
}

/// tag 名：git 允许的字符很多，这里只收发布用得到的。子目录的 tag 带 `/`（如 `kimi-code/v0.1.0`），不能有空段。
fn is_tag(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && !text.starts_with(['.', '-'])
        && !text.starts_with('/')
        && !text.ends_with('/')
        && !text.contains("..")
        && !text.contains("//")
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/'))
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod parse_tests;
