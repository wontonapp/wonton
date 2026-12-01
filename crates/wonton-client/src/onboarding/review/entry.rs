//! 这一页的一项：是什么、列出什么、点完成时要装什么；也能转成视图里的那一行。

use wonton_protocol::{
    InstallPreview, OnboardingItemState, OnboardingReviewDetail, OnboardingReviewItem,
    OnboardingReviewKind, PluginIcon,
};

pub(in crate::onboarding) struct ReviewEntry {
    pub id: String,
    pub kind: OnboardingReviewKind,
    pub titles: Vec<String>,
    pub detail: Option<OnboardingReviewDetail>,
    pub icon: Option<PluginIcon>,
    /// 要装时的安装来源。
    pub source: Option<String>,
    pub preview: Option<InstallPreview>,
    pub state: OnboardingItemState,
}

impl ReviewEntry {
    pub(in crate::onboarding) fn new(
        id: &str,
        kind: OnboardingReviewKind,
        titles: Vec<String>,
    ) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            titles,
            detail: None,
            icon: None,
            source: None,
            preview: None,
            state: OnboardingItemState::Ready,
        }
    }

    /// 没改的一类：列现值、标“不变”，完成时不发请求。
    pub(in crate::onboarding) fn unchanged(
        id: &str,
        kind: OnboardingReviewKind,
        titles: Vec<String>,
    ) -> Self {
        let mut entry = Self::new(id, kind, titles);
        entry.detail = Some(OnboardingReviewDetail::Unchanged);
        entry
    }

    pub fn item(&self) -> OnboardingReviewItem {
        OnboardingReviewItem {
            id: self.id.clone(),
            kind: self.kind,
            titles: self.titles.clone(),
            detail: self.detail.clone(),
            icon: self.icon.clone(),
            permissions: self
                .preview
                .as_ref()
                .map_or_else(Vec::new, |preview| preview.permissions.clone()),
            notices: self
                .preview
                .as_ref()
                .map_or_else(Vec::new, |preview| preview.notices.clone()),
            state: self.state.clone(),
        }
    }

    pub(super) fn installs(&self) -> bool {
        self.source.is_some()
    }
}
