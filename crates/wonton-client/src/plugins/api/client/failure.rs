//! 传输层的两种失败：连不上、还没配对。壳按类别说话，配对界面据后者引导。

use super::*;

pub(crate) fn not_connected() -> PluginProblem {
    PluginProblem {
        reason: PluginFailure::TransportUnavailable,
        min_version: None,
        message: l10n!(CATALOG, language(), "plugins-api-not-connected"),
        settings: None,
    }
}

/// 这台手机还没有配对信息：不是连不上，是还没配对，壳据此引导去配对。
pub(crate) fn not_paired() -> PluginProblem {
    PluginProblem {
        reason: PluginFailure::NotPaired,
        min_version: None,
        message: l10n!(CATALOG, language(), "plugins-api-not-paired"),
        settings: None,
    }
}
