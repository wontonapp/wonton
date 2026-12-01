//! 请求失败的原因，和加上“在做什么”的上下文。

use super::super::languages::Languages;
use crate::l10n;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GitHubError {
    /// 连不上 GitHub，或者 GitHub 出错了。
    #[error("{0}")]
    Unavailable(String),
    /// 没有在时限内答完。
    #[error("{0}")]
    Timeout(String),
    /// 没有这个公开仓库，或者这个提交里没有这个文件。
    #[error("{0}")]
    NotFound(String),
    /// 文件超过了给的上限。
    #[error("{0}")]
    TooBig(String),
    /// GitHub 限速了（搜索 API）。
    #[error("{0}")]
    RateLimited(String),
}

impl GitHubError {
    pub(super) fn context(self, what: &str, langs: &Languages) -> Self {
        let join = |message: String| {
            l10n::text(
                langs,
                "plugin-settings-github-context",
                &[("what", what.into()), ("error", message.into())],
            )
        };
        match self {
            Self::Unavailable(m) => Self::Unavailable(join(m)),
            Self::Timeout(m) => Self::Timeout(join(m)),
            Self::NotFound(m) => Self::NotFound(join(m)),
            Self::TooBig(m) => Self::TooBig(join(m)),
            Self::RateLimited(m) => Self::RateLimited(join(m)),
        }
    }
}

pub(super) fn unavailable(what: &str, e: &reqwest::Error, langs: &Languages) -> GitHubError {
    if e.is_timeout() {
        GitHubError::Timeout(l10n::text(
            langs,
            "plugin-settings-github-timeout",
            &[("what", what.into())],
        ))
    } else {
        GitHubError::Unavailable(l10n::text(
            langs,
            "plugin-settings-github-unreachable",
            &[("what", what.into()), ("error", e.to_string().into())],
        ))
    }
}

pub(super) fn missing(langs: &Languages, what: &str) -> String {
    l10n::text(
        langs,
        "plugin-settings-github-missing",
        &[("what", what.into())],
    )
}
