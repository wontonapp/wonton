//! 进最后一页、给要装的取预览，预览完接着装。

use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::{InstallPreview, OnboardingCommit, OnboardingItemState, OnboardingStep};

use super::super::{OnboardingLink, lock};
use super::entries::entries;
use super::problems::{core_problem, plugin_failed};
use super::states::apply_preview;
use crate::l10n::{CATALOG, language};

impl OnboardingLink {
    /// 进最后一页：列出项，给要装的取预览。
    pub(in crate::onboarding) fn enter_review(self: &Arc<Self>) {
        let chat = self.chat.view();
        let models = self.models.borrow().clone();
        let (generation, review, sources) = {
            let mut state = lock(&self.state);
            state.review = entries(&state, &chat, &models);
            state.review_generation += 1;
            state.commit = OnboardingCommit::NotStarted;
            state.step = Some(OnboardingStep::Review);
            let sources: Vec<(String, String)> = state
                .review
                .iter()
                .filter(|entry| entry.state == OnboardingItemState::Preparing)
                .filter_map(|entry| Some((entry.id.clone(), entry.source.clone()?)))
                .collect();
            (self.generation(), state.review_generation, sources)
        };
        self.publish();
        for (id, source) in sources {
            self.spawn_preview(generation, review, id, source, false);
        }
    }

    /// `install` 为真时预览完接着装：点了完成以后的重试和重取预览。
    pub(super) fn spawn_preview(
        self: &Arc<Self>,
        generation: u64,
        review: u64,
        id: String,
        source: String,
        install: bool,
    ) {
        let link = self.clone();
        self.runtime.spawn(async move {
            // 和商店的确认页一样把缺的必需能力配好提供方；否则安装守卫会把带 requires 的
            // 引导应用当成旧核心的预览停下。
            let result = link
                .plugins
                .preview_install(source.clone())
                .await
                .map_err(|error| core_problem(&error));
            let preview = {
                let mut state = lock(&link.state);
                if link.generation() != generation || state.review_generation != review {
                    return;
                }
                let (_, email) = state.draft.profile_values(state.owner.as_ref());
                let email_filled = !email.trim().is_empty();
                let Some(entry) = state.review.iter_mut().find(|entry| entry.id == id) else {
                    return;
                };
                match result {
                    Ok(preview) => {
                        let confirmed = entry.preview.take().map(|old| old.permissions);
                        apply_preview(entry, preview, email_filled);
                        let preview = entry.preview.as_ref();
                        let changed = confirmed.is_some_and(|old| {
                            preview.is_some_and(|preview| preview.permissions != old)
                        });
                        if install && changed {
                            // 点完成确认的是列出的那些权限，变了就不能替主人装。
                            entry.state = OnboardingItemState::Blocked {
                                message: Some(l10n!(
                                    CATALOG,
                                    language(),
                                    "onboarding-review-permissions-changed"
                                )),
                            };
                            None
                        } else if install && entry.state == OnboardingItemState::Ready {
                            entry.state = OnboardingItemState::Waiting;
                            entry.preview.clone()
                        } else {
                            None
                        }
                    }
                    Err(problem) => {
                        entry.state = plugin_failed(problem);
                        None
                    }
                }
            };
            if let Some(preview) = preview {
                link.install(&id, preview);
            }
            link.publish();
        });
    }

    pub(super) fn install(self: &Arc<Self>, id: &str, preview: InstallPreview) {
        if let Err(error) = self
            .plugins
            .install(preview, Default::default(), Default::default())
        {
            let mut state = lock(&self.state);
            if let Some(entry) = state.review.iter_mut().find(|entry| entry.id == id) {
                entry.state = plugin_failed(core_problem(&error));
            }
        }
    }
}
