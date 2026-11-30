//! tag 列表：经 git 协议 v2 的 `ls-refs` 取，注解 tag 剥到它指向的提交。

use reqwest::StatusCode;

use super::super::languages::Languages;
use super::errors::unavailable;
use super::id::is_commit_id;
use super::read::{MAX_REFS_BYTES, read_limited};
use super::{GitHub, GitHubError, Repo, Tag};
use crate::l10n;

impl GitHub {
    /// 仓库的全部 tag。仓库不存在或不公开时 GitHub 要求登录（401），这里报 [`GitHubError::NotFound`]。
    pub async fn tags(&self, repo: &Repo, langs: &Languages) -> Result<Vec<Tag>, GitHubError> {
        let what = l10n::text(
            langs,
            "plugin-settings-github-tags-what",
            &[("repo", repo.to_string().into())],
        );
        let url = format!("{}/{repo}.git/git-upload-pack", self.git);
        let response = self
            .client
            .post(&url)
            .header("Content-Type", "application/x-git-upload-pack-request")
            .header("Accept", "application/x-git-upload-pack-result")
            .header("Git-Protocol", "version=2")
            .body(ls_refs_request())
            .send()
            .await
            .map_err(|e| unavailable(&what, &e, langs))?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
                return Err(GitHubError::NotFound(l10n::text(
                    langs,
                    "plugin-settings-github-no-repo",
                    &[("repo", repo.to_string().into())],
                )));
            }
            status => {
                return Err(GitHubError::Unavailable(l10n::text(
                    langs,
                    "plugin-settings-github-status",
                    &[
                        ("what", what.as_str().into()),
                        ("status", format!("{status}").into()),
                    ],
                )));
            }
        }
        let body = read_limited(response, MAX_REFS_BYTES, langs)
            .await
            .map_err(|e| e.context(&what, langs))?;
        parse_ls_refs(&body).map_err(|e| {
            GitHubError::Unavailable(l10n::text(
                langs,
                "plugin-settings-github-tags-parse",
                &[("repo", repo.to_string().into()), ("error", e.into())],
            ))
        })
    }
}

/// 一行 pkt-line：4 位十六进制的长度（含这 4 位）加内容。GitHub 对长度算错的请求回空响应，不报错。
fn pkt_line(payload: &str) -> String {
    format!("{:04x}{payload}", payload.len() + 4)
}

/// 只要 tag，注解 tag 带上它指向的提交（`peel`）。
fn ls_refs_request() -> String {
    [
        pkt_line("command=ls-refs\n"),
        "0001".to_owned(),
        pkt_line("peel\n"),
        pkt_line("ref-prefix refs/tags/\n"),
        "0000".to_owned(),
    ]
    .concat()
}

/// `ls-refs` 的响应：每行 `<对象> refs/tags/<名字>[ peeled:<提交>]`，以 `0000` 结束。
fn parse_ls_refs(body: &[u8]) -> Result<Vec<Tag>, String> {
    let mut tags = Vec::new();
    let mut rest = body;
    loop {
        let (len, after) = rest.split_at_checked(4).ok_or("响应在结束标记前断了")?;
        let len = std::str::from_utf8(len)
            .ok()
            .and_then(|l| usize::from_str_radix(l, 16).ok())
            .ok_or("pkt-line 的长度不是十六进制")?;
        if len == 0 {
            return Ok(tags);
        }
        let (line, after) = len
            .checked_sub(4)
            .and_then(|n| after.split_at_checked(n))
            .ok_or("pkt-line 的长度不对")?;
        rest = after;
        let line = std::str::from_utf8(line).map_err(|_| "ref 不是 UTF-8")?;
        if let Some(tag) = parse_ref(line.trim_end_matches('\n')) {
            tags.push(tag);
        }
    }
}

fn parse_ref(line: &str) -> Option<Tag> {
    let mut parts = line.split(' ');
    let object = parts.next()?;
    let name = parts.next()?.strip_prefix("refs/tags/")?;
    let peeled = parts.find_map(|attr| attr.strip_prefix("peeled:"));
    let commit = peeled.unwrap_or(object);
    is_commit_id(commit).then(|| Tag {
        name: name.to_owned(),
        commit: commit.to_owned(),
    })
}

#[cfg(test)]
#[path = "tags_tests.rs"]
mod tags_tests;
