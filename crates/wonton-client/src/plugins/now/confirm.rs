//! 确认页和“要不要请主人拿主意”的判定（ADR-0017、ADR-0024），以及排队。

use std::collections::VecDeque;
use std::sync::Arc;

use wonton_protocol::{InstallPreview, StoreConfirmation};

use super::super::PluginsLink;

/// 这份预览要不要主人看过才能装或升级。规则和确认页一致（ADR-0017），只是决定从壳挪进了核心：
/// 装不了、缺资料、要用设备、有核心不支持的权限、缺 `requires` 要一起装、widget 能力变多；安装时高风险权限、
/// widget 能力或醒目提醒（内存、架构、自动登录这类说明不拦）；更新时权限有变，或这个插件有 Bot 开了
/// “始终允许”（ADR-0024）。
pub(super) fn needs_confirmation(preview: &InstallPreview, upgrade: bool) -> bool {
    if preview.blocked.is_some()
        || preview.missing_profile.is_some()
        || preview.install_gate == wonton_protocol::Gate::AskAdmin
        || (!upgrade
            && preview
                .audience
                .as_ref()
                .is_some_and(|view| !view.choices.is_empty() || view.notice.is_some()))
        || !preview.always_allowed.is_empty()
        // 想用它的应用要主人勾：升级页给开关，不能静默升过去（ADR-0053 第 3 条）。旧核给不了开关。
        || (preview.upgrade_connects && !preview.wanting_plugins.is_empty())
        || preview
            .devices
            .as_ref()
            .is_some_and(|devices| !devices.is_empty())
        || !preview.missing_requires.is_empty()
        || preview
            .permissions
            .iter()
            .any(|line| !line.supported || line.added)
        || preview
            .widget_capabilities
            .iter()
            .any(|capability| capability.added)
    {
        return true;
    }
    if upgrade {
        return false;
    }
    preview.notices.iter().any(|notice| notice.emphasis)
        || preview.permissions.iter().any(|line| line.risk.is_some())
        || !preview.widget_capabilities.is_empty()
}

impl PluginsLink {
    /// `DismissStoreConfirmation`：关掉确认页，没装也没升；还有排着队的就放下一条进来。
    pub(crate) fn dismiss_confirmation(&self) {
        let next = self.next_confirmation();
        self.view.send_modify(|view| view.confirmation = next);
    }

    /// 主人在确认页上点安装或升级（和 [`super::super::tasks`] 的入口同一处）：确认页清掉，放下一条。
    pub(crate) fn resolve_confirmation(self: &Arc<Self>, preview: &InstallPreview) {
        let confirmed = self
            .view
            .borrow()
            .confirmation
            .as_ref()
            .is_some_and(|confirmation| confirmation_preview(confirmation).id == preview.id);
        if confirmed {
            let next = self.next_confirmation();
            self.view.send_modify(|view| view.confirmation = next);
        }
    }

    pub(super) fn offer_confirmation(&self, confirmation: StoreConfirmation) {
        if self.view.borrow().confirmation.is_some() {
            self.queued_confirmations()
                .lock()
                .expect("the confirmations lock never panics")
                .push_back(confirmation);
            return;
        }
        self.view
            .send_modify(|view| view.confirmation = Some(confirmation));
    }

    fn next_confirmation(&self) -> Option<StoreConfirmation> {
        self.queued_confirmations()
            .lock()
            .expect("the confirmations lock never panics")
            .pop_front()
    }

    /// 排队换服务器时作废：字段挂在作用域上，跟别的一起换。
    pub(super) fn queued_confirmations(&self) -> &std::sync::Mutex<VecDeque<StoreConfirmation>> {
        &self.confirmations
    }
}

pub(super) fn confirmation_preview(confirmation: &StoreConfirmation) -> &InstallPreview {
    match confirmation {
        StoreConfirmation::Install { preview } | StoreConfirmation::Upgrade { preview } => preview,
    }
}
