use super::super::languages::Languages;
use super::super::manager::InstallError;
use wonton_protocol::{StoreFailure, StoreProblem};

/// 官方索引这次没取到：上次的索引里没有新版本，不等于真的没有。
pub(super) fn index_unavailable(problem: StoreProblem, langs: &Languages) -> InstallError {
    let details = crate::l10n::text(
        langs,
        "plugin-settings-upgrade-index-unavailable",
        &[("details", problem.details.into())],
    );
    match problem.reason {
        StoreFailure::Unreachable | StoreFailure::Timeout | StoreFailure::RateLimited => {
            InstallError::SourceUnavailable(details)
        }
        StoreFailure::IndexTooNew => InstallError::Unsupported(details),
        _ => InstallError::UpstreamUnavailable(details),
    }
}
