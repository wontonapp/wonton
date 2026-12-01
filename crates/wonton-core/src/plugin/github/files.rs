//! 取单个文件：raw 优先，超时且提交号固定时重取一次；raw 不通时经 API。

use reqwest::StatusCode;

use super::super::languages::Languages;
use super::errors::{missing, unavailable};
use super::id::is_commit_id;
use super::read::read_limited;
use super::{GitHub, GitHubError, Repo};
use crate::l10n;

impl GitHub {
    /// 某个提交里的一个文件，超过 `max` 字节时报错。
    pub async fn file(
        &self,
        repo: &Repo,
        commit: &str,
        path: &str,
        max: u64,
        langs: &Languages,
    ) -> Result<Vec<u8>, GitHubError> {
        let url = format!("{}/{repo}/{commit}/{path}", self.raw);
        let what = l10n::text(
            langs,
            "plugin-settings-github-file-what",
            &[
                ("repo", repo.to_string().into()),
                ("commit", commit.into()),
                ("path", path.into()),
            ],
        );
        let result = self.file_once(&url, &what, max, langs).await;
        // 直连会偶发卡在首字节或正文。只有内容不变的提交可以整文件重取；丢弃半个响应，仍核对大小和摘要。
        if is_commit_id(commit) && matches!(&result, Err(GitHubError::Timeout(_))) {
            tracing::info!(%repo, %commit, %path, "取文件超时，重取一次");
            return self.file_once(&url, &what, max, langs).await;
        }
        result
    }

    async fn file_once(
        &self,
        url: &str,
        what: &str,
        max: u64,
        langs: &Languages,
    ) -> Result<Vec<u8>, GitHubError> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| unavailable(what, &e, langs))?;
        match response.status() {
            StatusCode::OK => read_limited(response, max, langs)
                .await
                .map_err(|e| e.context(what, langs)),
            StatusCode::NOT_FOUND => Err(GitHubError::NotFound(missing(langs, what))),
            status => Err(GitHubError::Unavailable(l10n::text(
                langs,
                "plugin-settings-github-status",
                &[
                    ("what", what.into()),
                    ("status", format!("{status}").into()),
                ],
            ))),
        }
    }

    /// 任意地址的文件，超过 `max` 字节时报错：第三方索引可以放在任何静态托管上。走同一个客户端，代理和超时都一样。
    pub async fn url(
        &self,
        url: &reqwest::Url,
        max: u64,
        langs: &Languages,
    ) -> Result<Vec<u8>, GitHubError> {
        let what = l10n::text(
            langs,
            "plugin-settings-github-url-what",
            &[("url", url.as_str().into())],
        );
        let response = self
            .client
            .get(url.clone())
            .send()
            .await
            .map_err(|e| unavailable(&what, &e, langs))?;
        match response.status() {
            StatusCode::OK => read_limited(response, max, langs)
                .await
                .map_err(|e| e.context(&what, langs)),
            StatusCode::NOT_FOUND => Err(GitHubError::NotFound(missing(langs, url.as_str()))),
            status => Err(GitHubError::Unavailable(l10n::text(
                langs,
                "plugin-settings-github-status",
                &[
                    ("what", what.as_str().into()),
                    ("status", format!("{status}").into()),
                ],
            ))),
        }
    }

    /// 经 API 取文件，给 raw 不通时用。不带令牌时每个出口 IP 每小时 60 次，所以不用它取别的。
    pub async fn file_via_api(
        &self,
        repo: &Repo,
        reference: &str,
        path: &str,
        max: u64,
        langs: &Languages,
    ) -> Result<Vec<u8>, GitHubError> {
        let what = l10n::text(
            langs,
            "plugin-settings-github-api-what",
            &[
                ("repo", repo.to_string().into()),
                ("reference", reference.into()),
                ("path", path.into()),
            ],
        );
        let response = self
            .client
            .get(format!(
                "{}/repos/{repo}/contents/{path}?ref={reference}",
                self.api
            ))
            .header("Accept", "application/vnd.github.raw+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(|e| unavailable(&what, &e, langs))?;
        match response.status() {
            StatusCode::OK => read_limited(response, max, langs)
                .await
                .map_err(|e| e.context(&what, langs)),
            StatusCode::NOT_FOUND => Err(GitHubError::NotFound(missing(langs, &what))),
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                Err(GitHubError::RateLimited(l10n::text(
                    langs,
                    "plugin-settings-github-rate-limited",
                    &[("what", what.as_str().into())],
                )))
            }
            status => Err(GitHubError::Unavailable(l10n::text(
                langs,
                "plugin-settings-github-api-status",
                &[
                    ("what", what.as_str().into()),
                    ("status", format!("{status}").into()),
                ],
            ))),
        }
    }
}
