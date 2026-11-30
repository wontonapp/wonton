//! 写存档失败时的提示。

use super::*;

pub(in crate::pages) fn storage_problem(error: &CoreError) -> PagesProblem {
    PagesProblem {
        reason: Some(PagesFailure::StorageWrite),
        message: l10n!(
            CATALOG,
            language(),
            "pages-storage-problem",
            error = error.to_string()
        ),
    }
}
