//! 点完成：从没做完的那一项接着做，保存资料和助手，再标记“走完了”。

use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::{
    CoreError, HomeStatus, OnboardingCommit, OnboardingItemState, OnboardingStep, OnboardingUpdate,
};

use super::super::assistant::ASSISTANT;
use super::super::{OnboardingLink, api, assistant, invalid, lock};
use super::entries::PROFILE;
use super::problems::plugin_failed;
use super::states::can_commit;
use crate::l10n::{CATALOG, language};

impl OnboardingLink {
    /// 点完成，或者重试停下来的资料：从没做完的那一项接着做。
    pub(in crate::onboarding) fn commit(self: &Arc<Self>) -> Result<(), CoreError> {
        {
            let mut state = lock(&self.state);
            if state.commit != OnboardingCommit::NotStarted || !can_commit(&state.review) {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "onboarding-review-items-not-ready"
                )));
            }
            state.commit = OnboardingCommit::Running;
            state.problem = None;
        }
        self.publish();
        let link = self.clone();
        let generation = self.generation();
        self.runtime.spawn(async move {
            let saved = link.save_profile(generation).await
                && link.save_assistant(generation).await
                && link.finish(generation).await;
            if !saved {
                if link.generation() == generation {
                    lock(&link.state).commit = OnboardingCommit::NotStarted;
                    link.publish();
                }
                return;
            }
            link.start_installs(generation);
        });
        Ok(())
    }

    async fn save_profile(&self, generation: u64) -> bool {
        if !self.pending(PROFILE) {
            return true;
        }
        // 服务器太旧，资料这一步整步没显示：不存，也不让完成卡在这里。
        if lock(&self.state)
            .unavailable
            .contains(&OnboardingStep::Profile)
        {
            self.set_entry(PROFILE, OnboardingItemState::Done);
            return true;
        }
        let update = {
            let state = lock(&self.state);
            state.draft.profile_update(state.owner.as_ref())
        };
        let Some(update) = update else {
            self.set_entry(PROFILE, OnboardingItemState::Done);
            return true;
        };
        self.set_entry(PROFILE, OnboardingItemState::Running);
        let result = match self.plugins.api() {
            Ok(api) => api::save_me(&api, &update).await,
            Err(problem) => Err(problem),
        };
        if self.generation() != generation {
            return false;
        }
        match result {
            Ok(saved) => {
                if let Some(name) = saved.display_name.clone() {
                    self.chat.set_owner_display_name(name);
                }
                {
                    let mut state = lock(&self.state);
                    state.owner = Some(saved);
                    state.draft.profile = None;
                }
                self.set_entry(PROFILE, OnboardingItemState::Done);
                true
            }
            Err(problem) => {
                self.set_entry(PROFILE, plugin_failed(problem));
                false
            }
        }
    }

    async fn save_assistant(&self, generation: u64) -> bool {
        if !self.pending(ASSISTANT) {
            return true;
        }
        let chat = self.chat.view();
        let update = {
            let state = lock(&self.state);
            let current = assistant::current_name(&state, &chat);
            state
                .draft
                .assistant_update(current.as_deref())
                .zip(assistant::default_bot(&state))
        };
        let Some((name, bot)) = update else {
            self.set_entry(ASSISTANT, OnboardingItemState::Done);
            return true;
        };
        self.set_entry(ASSISTANT, OnboardingItemState::Running);
        let result = match self.plugins.api() {
            Ok(api) => api::rename_bot(&api, &bot.plugin_id, name).await,
            Err(problem) => Err(problem),
        };
        if self.generation() != generation {
            return false;
        }
        match result {
            Ok(_) => {
                lock(&self.state).draft.assistant = None;
                self.set_entry(ASSISTANT, OnboardingItemState::Done);
                true
            }
            Err(problem) => {
                self.set_entry(ASSISTANT, plugin_failed(problem));
                false
            }
        }
    }

    async fn finish(&self, generation: u64) -> bool {
        if lock(&self.state).onboarding.is_none() {
            return false;
        }
        let update = OnboardingUpdate {
            step: Some(OnboardingStep::Finished),
            agent_intro: None,
        };
        let result = match self.plugins.api() {
            Ok(api) => api::update(&api, &update).await,
            Err(problem) => Err(problem),
        };
        if self.generation() != generation {
            return false;
        }
        let mut state = lock(&self.state);
        match result {
            Ok(onboarding) => {
                state.onboarding = Some(onboarding);
                state.bot_refreshing = self.home.view().status != HomeStatus::Connected;
                state.bot_problem = None;
                state.revision += 1;
                true
            }
            Err(problem) => {
                state.problem = Some(problem);
                false
            }
        }
    }
}
