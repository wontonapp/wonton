//! 一项的状态怎么定：预览结果的落地、完成按钮能不能点、插件任务进展的跟随。

use wonton_l10n::l10n;
use wonton_protocol::{
    InstallPreview, OnboardingItemProblem, OnboardingItemState, PluginProblem, PluginTask,
    PluginTaskState,
};

use super::ReviewEntry;
use crate::l10n::{CATALOG, language};

/// 取到预览后定下这一项：装不了的、要先填资料而资料页没填邮箱的，完成不能点。
pub(super) fn apply_preview(entry: &mut ReviewEntry, preview: InstallPreview, email_filled: bool) {
    entry.icon = preview.icon.clone().or_else(|| entry.icon.take());
    entry.state = match (&preview.blocked, &preview.missing_profile) {
        // 安装进展按插件 ID 对到这一项上，对不上就看不到进展。
        _ if preview.id != entry.id => OnboardingItemState::Blocked {
            message: Some(l10n!(
                CATALOG,
                language(),
                "onboarding-review-source-mismatch",
                installed = preview.id.as_str(),
                listed = entry.id.as_str()
            )),
        },
        (Some(message), _) => OnboardingItemState::Blocked {
            message: Some(message.clone()),
        },
        (None, Some(message)) if !email_filled => OnboardingItemState::Blocked {
            message: Some(message.clone()),
        },
        _ => OnboardingItemState::Ready,
    };
    entry.preview = Some(preview);
}

pub(in crate::onboarding) fn can_commit(entries: &[ReviewEntry]) -> bool {
    entries.iter().all(|entry| {
        matches!(
            entry.state,
            OnboardingItemState::Ready | OnboardingItemState::Done
        )
    })
}

/// 插件任务的进展落到对应的项上。只看点了完成以后发起的安装。
pub(in crate::onboarding) fn follow_tasks(
    entries: &mut [ReviewEntry],
    tasks: &[PluginTask],
) -> bool {
    let mut changed = false;
    for entry in entries.iter_mut().filter(|entry| entry.installs()) {
        // 失败和不确定都不是这一项在这里的终点：重试以后上一份快照还带着旧的那次失败，不能让它把刚起来的
        // 安装卡住。
        if !matches!(
            entry.state,
            OnboardingItemState::Waiting
                | OnboardingItemState::Running
                | OnboardingItemState::Failed { .. }
                | OnboardingItemState::Uncertain { .. }
        ) {
            continue;
        }
        let Some(task) = tasks.iter().find(|task| task.id == entry.id) else {
            continue;
        };
        tracing::debug!(id = entry.id.as_str(), ?entry.state, ?task.state, "followed a task");
        let next = match &task.state {
            PluginTaskState::Running => OnboardingItemState::Running,
            PluginTaskState::Succeeded => OnboardingItemState::Done,
            PluginTaskState::Failed { reason, message } => OnboardingItemState::Failed {
                problem: OnboardingItemProblem::Plugin {
                    problem: PluginProblem {
                        reason: *reason,
                        min_version: None,
                        message: message.clone(),
                        settings: None,
                    },
                },
            },
            PluginTaskState::Uncertain { message, .. } => OnboardingItemState::Uncertain {
                message: message.clone(),
            },
        };
        if entry.state != next {
            entry.state = next;
            changed = true;
        }
    }
    changed
}
