//! 失败怎么归成插件问题、一项按失败怎么显示。

use wonton_protocol::{
    CoreError, OnboardingItemProblem, OnboardingItemState, PluginFailure, PluginProblem,
};

pub(super) fn plugin_failed(problem: PluginProblem) -> OnboardingItemState {
    OnboardingItemState::Failed {
        problem: OnboardingItemProblem::Plugin { problem },
    }
}

pub(super) fn core_problem(error: &CoreError) -> PluginProblem {
    let reason = match error {
        CoreError::InvalidInput { .. } => PluginFailure::Invalid,
        CoreError::TransportUnavailable { .. } => PluginFailure::TransportUnavailable,
        CoreError::Unauthorized { .. } => PluginFailure::Unauthorized,
        // 插件接口不报这一类（它的 403 归 Unauthorized）；真到了按服务器那边的问题说，不让人去重新配对。
        CoreError::Forbidden { .. } => PluginFailure::Upstream,
        CoreError::Storage { .. } | CoreError::NotReady { .. } | CoreError::Upstream { .. } => {
            PluginFailure::Upstream
        }
        CoreError::ServerTooOld { .. } => PluginFailure::ServerTooOld,
        // 引导流程不写设置，走不到这一类；按输入错误说。
        CoreError::SettingsInvalid { .. } => PluginFailure::Invalid,
    };
    PluginProblem {
        reason,
        message: error.to_string(),
        min_version: None,
        settings: None,
    }
}
