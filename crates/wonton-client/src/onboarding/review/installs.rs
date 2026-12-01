//! 完成以后的安装：交给家里的服务器，把任务进展对到项上，失败的那一项重试。

use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::{CoreError, OnboardingCommit, OnboardingItemState};

use super::super::{OnboardingLink, invalid, lock};
use super::states::follow_tasks;
use crate::l10n::{CATALOG, language};

impl OnboardingLink {
    pub(super) fn set_entry(&self, id: &str, next: OnboardingItemState) {
        let mut state = lock(&self.state);
        if let Some(entry) = state.review.iter_mut().find(|entry| entry.id == id) {
            entry.state = next;
        }
        drop(state);
        self.publish();
    }

    pub(super) fn pending(&self, id: &str) -> bool {
        lock(&self.state)
            .review
            .iter()
            .any(|entry| entry.id == id && entry.state != OnboardingItemState::Done)
    }

    pub(super) fn start_installs(self: &Arc<Self>, generation: u64) {
        let mut installs = Vec::new();
        let mut previews = Vec::new();
        let review = {
            let mut state = lock(&self.state);
            if self.generation() != generation {
                return;
            }
            state.commit = OnboardingCommit::Done;
            for entry in &mut state.review {
                if entry.state == OnboardingItemState::Done {
                    continue;
                }
                // 不用装的（资料、助手、模型）随“走完了”一起保存好了。
                let (Some(preview), Some(source)) = (entry.preview.clone(), entry.source.clone())
                else {
                    entry.state = OnboardingItemState::Done;
                    continue;
                };
                // 要邮箱的预览是在保存资料之前取的，按它装会被拒，重取一次。取到之前不是 Waiting：
                // 同一个插件以前的任务还在列表里，不能把它的结果当成这次的。
                if preview.missing_profile.is_some() {
                    entry.state = OnboardingItemState::Preparing;
                    previews.push((entry.id.clone(), source));
                } else {
                    entry.state = OnboardingItemState::Waiting;
                    installs.push((entry.id.clone(), preview));
                }
            }
            state.review_generation
        };
        // 都交给家里的服务器：它单独执行安装，App 关掉也照样装完（ADR-0017）。
        for (id, preview) in installs {
            self.install(&id, preview);
        }
        for (id, source) in previews {
            self.spawn_preview(generation, review, id, source, true);
        }
        let tasks = self.plugins.view().tasks;
        follow_tasks(&mut lock(&self.state).review, &tasks);
        self.publish();
    }

    pub(in crate::onboarding) fn retry_item(self: &Arc<Self>, id: &str) -> Result<(), CoreError> {
        let (commit, source, failed) = {
            let state = lock(&self.state);
            let entry = state
                .review
                .iter()
                .find(|entry| entry.id == id)
                .ok_or_else(|| {
                    invalid(&l10n!(
                        CATALOG,
                        language(),
                        "onboarding-review-item-missing"
                    ))
                })?;
            (
                state.commit,
                entry.source.clone(),
                matches!(entry.state, OnboardingItemState::Failed { .. }),
            )
        };
        if !failed || commit == OnboardingCommit::Running {
            return Err(invalid(&l10n!(
                CATALOG,
                language(),
                "onboarding-review-no-failure"
            )));
        }
        let Some(source) = source else {
            // 资料保存失败，从没做完的提交接着做。
            self.set_entry(id, OnboardingItemState::Ready);
            return self.commit();
        };
        let review = {
            let mut state = lock(&self.state);
            let entry = state.review.iter_mut().find(|entry| entry.id == id);
            if let Some(entry) = entry {
                entry.state = OnboardingItemState::Preparing;
                entry.preview = None;
            }
            state.review_generation
        };
        self.publish();
        let install = commit == OnboardingCommit::Done;
        self.spawn_preview(self.generation(), review, id.to_owned(), source, install);
        Ok(())
    }
}
