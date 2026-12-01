//! 从 GitHub 上的公开仓库取插件包（插件规范的“来源”）：tag 经 git 协议 v2 的 `ls-refs` 解析成提交，文件按提交从
//! `raw.githubusercontent.com` 取。两者都不计入 GitHub API 的额度（不带令牌时每小时 60 次），核心也不存 GitHub 令牌。
//! 下载经主人的代理（[`CoreProxy`](super::egress::core_proxy::CoreProxy)）。

mod errors;
mod files;
mod id;
mod open;
mod read;
mod search;
mod tags;
mod tree;
mod types;

pub use self::errors::GitHubError;
pub use self::id::is_commit_id;
pub use self::types::{Found, Repo, SearchPage, Tag};

#[derive(Debug, Clone)]
pub struct GitHub {
    client: reqwest::Client,
    /// `https://github.com`，git 协议走这里。
    git: String,
    /// `https://raw.githubusercontent.com`。
    raw: String,
    /// `https://api.github.com`：搜索社区插件，raw 不通时取官方索引。
    api: String,
}

#[cfg(test)]
mod http_tests;
