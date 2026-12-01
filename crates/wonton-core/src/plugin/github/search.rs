//! 搜索社区插件：GitHub 的搜索 API，按星数从多到少。

use reqwest::StatusCode;

use super::super::languages::Languages;
use super::errors::unavailable;
use super::read::{MAX_REFS_BYTES, read_limited};
use super::types::{Found, Repo, SearchPage};
use super::{GitHub, GitHubError};
use crate::l10n;

#[derive(serde::Deserialize)]
struct SearchResponse {
    total_count: u32,
    items: Vec<SearchItem>,
}

#[derive(serde::Deserialize)]
struct SearchItem {
    name: String,
    owner: SearchOwner,
    stargazers_count: u32,
    #[serde(default)]
    pushed_at: Option<String>,
}

#[derive(serde::Deserialize)]
struct SearchOwner {
    login: String,
}

impl GitHub {
    /// 搜索 API 的一页（`page` 从 1 开始，每页 100 个，按星数从多到少）。不带令牌时每个出口 IP 每分钟 10 次，
    /// 超了 GitHub 回 403 或 429，报 [`GitHubError::RateLimited`]。
    pub async fn search(
        &self,
        query: &str,
        page: u32,
        langs: &Languages,
    ) -> Result<SearchPage, GitHubError> {
        let page = page.to_string();
        let url = reqwest::Url::parse_with_params(
            &format!("{}/search/repositories", self.api),
            [
                ("q", query),
                ("sort", "stars"),
                ("order", "desc"),
                ("per_page", "100"),
                ("page", page.as_str()),
            ],
        )
        .map_err(|e| {
            GitHubError::Unavailable(l10n::text(
                langs,
                "plugin-settings-github-search-url",
                &[("error", e.to_string().into())],
            ))
        })?;
        let response = self
            .client
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(|e| unavailable(&search_what(langs), &e, langs))?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                return Err(GitHubError::RateLimited(l10n::text(
                    langs,
                    "plugin-settings-github-rate-limited-plain",
                    &[],
                )));
            }
            status => {
                return Err(GitHubError::Unavailable(l10n::text(
                    langs,
                    "plugin-settings-github-search-status",
                    &[("status", format!("{status}").into())],
                )));
            }
        }
        let body = read_limited(response, MAX_REFS_BYTES, langs).await?;
        let found: SearchResponse = serde_json::from_slice(&body).map_err(|e| {
            GitHubError::Unavailable(l10n::text(
                langs,
                "plugin-settings-github-search-parse",
                &[("error", e.to_string().into())],
            ))
        })?;
        Ok(SearchPage {
            total: found.total_count,
            repos: found
                .items
                .into_iter()
                .map(|item| Found {
                    repo: Repo {
                        owner: item.owner.login,
                        name: item.name,
                    },
                    stars: item.stargazers_count,
                    pushed_at: item.pushed_at.unwrap_or_default(),
                })
                .collect(),
        })
    }
}

fn search_what(langs: &Languages) -> String {
    l10n::text(langs, "plugin-settings-github-search-what", &[])
}
