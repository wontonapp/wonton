//! 解析来源用 `ls-refs` 查 tag、提交号原样用；GitHub 的错误归到装卸的错误类别。

use super::super::github::{GitHub, GitHubError};
use super::super::install_error::InstallError;
use super::super::languages::Languages;
use super::origin::{Origin, Trust};
use super::parse::{SourceRef, Wanted};
use super::release::latest;
use crate::l10n;

/// 把来源解析成提交：tag 经 `ls-refs` 查，提交号原样用。
pub async fn resolve(
    github: &GitHub,
    source: &SourceRef,
    langs: &Languages,
) -> Result<Origin, InstallError> {
    let repo = source.without_version();
    let (tag, commit) = match &source.wanted {
        Wanted::Commit(commit) => (None, commit.clone()),
        Wanted::Tag(name) => {
            let tags = github
                .tags(&source.repo, langs)
                .await
                .map_err(github_error)?;
            let tag = tags.into_iter().find(|t| &t.name == name).ok_or_else(|| {
                InstallError::NotFound(l10n::text(
                    langs,
                    "plugin-settings-github-no-tag",
                    &[
                        ("repo", source.repo.to_string().into()),
                        ("tag", name.as_str().into()),
                    ],
                ))
            })?;
            (Some(tag.name), tag.commit)
        }
        Wanted::Latest => {
            let tags = github
                .tags(&source.repo, langs)
                .await
                .map_err(github_error)?;
            let tag = latest(tags, source.tag_prefix()).ok_or_else(|| {
                InstallError::NotFound(l10n::text(
                    langs,
                    "plugin-settings-github-no-release",
                    &[("repo", source.repo.to_string().into())],
                ))
            })?;
            (Some(tag.name), tag.commit)
        }
    };
    Ok(Origin {
        repo,
        tag,
        commit,
        trust: Trust::Community,
        index: None,
    })
}

pub(in crate::plugin) fn github_error(e: GitHubError) -> InstallError {
    match e {
        GitHubError::Unavailable(m) | GitHubError::Timeout(m) | GitHubError::RateLimited(m) => {
            InstallError::SourceUnavailable(m)
        }
        GitHubError::NotFound(m) => InstallError::NotFound(m),
        GitHubError::TooBig(m) => InstallError::Invalid(m),
    }
}
