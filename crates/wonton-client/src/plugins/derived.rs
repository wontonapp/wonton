//! 派生字段：可更新的应用、侧边栏计数和设置红点，跟着输入在同一个发布里重算。

use wonton_protocol::PluginsViewModel;

use super::PluginsLink;
use super::now;

impl PluginsLink {
    /// 派生字段跟着输入重算：可更新的应用和侧边栏都由已安装列表、商店、任务忙闲和核心升级页算出来。
    pub(crate) fn refresh_derived(&self) {
        self.view.send_if_modified(Self::derive);
    }

    /// 改了派生字段的输入就在同一个发布里调它：订阅者不会看到“列表已经变了、可更新数和设置红点还是旧的”
    /// 中间状态（测试按事件断言时会正好撞上）。值没变时返回 false。
    /// 应用行由页面那边算（`set_sidebar_apps`），这里只跟可更新数和设置红点。
    pub(crate) fn derive(view: &mut PluginsViewModel) -> bool {
        let mut changed = Self::reconcile_starts(view);
        changed |= Self::sync_task_progress(view);
        changed |= Self::sync_update_batch(view);
        let updatable = now::updatable(view);
        changed |= view.updatable != updatable;
        view.updatable = updatable.clone();
        let updates = updatable.len() as u32;
        changed |= view.sidebar.updates != updates;
        view.sidebar.updates = updates;
        let settings_badge = view.core_upgrade.is_prompting();
        changed |= view.sidebar.settings_badge != settings_badge;
        view.sidebar.settings_badge = settings_badge;
        changed
    }

    /// 页面那边算好的“我的应用”行（ADR-0095）：侧边栏和编辑态都渲染这一份。
    pub(crate) fn set_sidebar_apps(&self, apps: Vec<wonton_protocol::SidebarApp>, more_apps: bool) {
        let changed = self.view.send_if_modified(|view| {
            let changed = view.sidebar.apps != apps || view.sidebar.more_apps != more_apps;
            view.sidebar.apps = apps;
            view.sidebar.more_apps = more_apps;
            changed
        });
        if changed {
            self.refresh_derived();
        }
    }
}
