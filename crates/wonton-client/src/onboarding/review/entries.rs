//! 按记下的选择列出这一页的项。

use std::collections::HashSet;

use wonton_protocol::{
    AgentModelsViewModel, ChatViewModel, OnboardingItemState, OnboardingReviewDetail,
    OnboardingReviewKind, OnboardingStep, normalized_email,
};

use super::super::LocalState;
use super::super::assistant::{assistant_entry, model_entry};
use super::ReviewEntry;

pub(super) const PROFILE: &str = "profile";
const APPS: &str = "apps";

/// 按记下的选择列出这一页的项。要装的插件先是 `Preparing`，取到预览后再定。
/// 资料、助手、模型、应用各至少一行：改了的列要提交的值，没改的列现值、标“不变”。显不出来的步不列。
pub(super) fn entries(
    state: &LocalState,
    chat: &ChatViewModel,
    models: &AgentModelsViewModel,
) -> Vec<ReviewEntry> {
    let Some(onboarding) = state.onboarding.as_ref() else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    // 服务器太旧没显示资料这一步时不列它：它存不了。
    if !state.unavailable.contains(&OnboardingStep::Profile) {
        entries.push(profile_entry(state));
    }
    if !state.unavailable.contains(&OnboardingStep::Assistant) {
        entries.push(assistant_entry(state, chat));
    }
    if !state.unavailable.contains(&OnboardingStep::Model) {
        entries.push(model_entry(state, models));
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let needs = state.draft.needs(onboarding);
    let mut apps: Vec<ReviewEntry> = onboarding
        .needs
        .iter()
        .filter(|need| needs.contains(&need.id))
        .flat_map(|need| &need.plugins)
        .filter(|plugin| plugin.installed_version.is_none() && seen.insert(plugin.id.as_str()))
        .map(|plugin| {
            let mut entry = ReviewEntry::new(
                &plugin.id,
                OnboardingReviewKind::App,
                vec![plugin.title.clone()],
            );
            entry.icon = plugin.icon.clone();
            prepare(
                &mut entry,
                Some(plugin.source.clone()),
                plugin.blocked.clone(),
            );
            entry
        })
        .collect();
    if apps.is_empty() {
        apps.push(ReviewEntry::unchanged(
            APPS,
            OnboardingReviewKind::App,
            Vec::new(),
        ));
    }
    entries.extend(apps);
    entries
}

fn profile_entry(state: &LocalState) -> ReviewEntry {
    let owner = state.owner.as_ref();
    let (name, email) = state.draft.profile_values(owner);
    match state.draft.profile_update(owner) {
        Some(_) => {
            let mut entry = ReviewEntry::new(
                PROFILE,
                OnboardingReviewKind::Profile,
                vec![name.trim().to_owned()],
            );
            entry.detail =
                normalized_email(Some(&email)).map(|email| OnboardingReviewDetail::Email {
                    email: email.to_owned(),
                });
            entry
        }
        None => ReviewEntry::unchanged(
            PROFILE,
            OnboardingReviewKind::Profile,
            vec![name.trim().to_owned()],
        ),
    }
}

fn prepare(entry: &mut ReviewEntry, source: Option<String>, blocked: Option<String>) {
    entry.state = match (&source, blocked) {
        (_, Some(message)) => OnboardingItemState::Blocked {
            message: Some(message),
        },
        (Some(_), None) => OnboardingItemState::Preparing,
        (None, None) => OnboardingItemState::Blocked { message: None },
    };
    entry.source = source;
}
