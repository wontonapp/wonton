//! 页面操作的分发：共用应用的加载结果归分享，其余交给页面作用域。

use wonton_protocol::PageAction;

use super::super::*;

impl ClientCore {
    pub(super) fn page_action(&self, scope: &Scope, action: PageAction) -> Result<(), CoreError> {
        match action {
            PageAction::TabLoadFailed { page, status } => {
                if is_shared_page(&page) {
                    self.shared_page_failed(scope, page, status)
                } else {
                    scope
                        .pages
                        .dispatch(PageAction::TabLoadFailed { page, status })
                }
            }
            PageAction::TabLoadSucceeded { page } => {
                if is_shared_page(&page) {
                    self.shared_page_loaded(scope, page)
                } else {
                    scope.pages.dispatch(PageAction::TabLoadSucceeded { page })
                }
            }
            action @ (PageAction::OpenPage { .. }
            | PageAction::ClosePage
            | PageAction::AddMyApp { .. }
            | PageAction::RemoveMyApp { .. }
            | PageAction::MoveMyApp { .. }
            | PageAction::SetAutoAddApps { .. }
            | PageAction::RetryMyAppSync
            | PageAction::AddMyAppUrl { .. }
            | PageAction::AddPanelPage { .. }
            | PageAction::RemovePanelPage { .. }
            | PageAction::MovePanelPage { .. }
            | PageAction::SelectPanelPage { .. }
            | PageAction::SetBotPinConsent { .. }
            | PageAction::PinCurrentPage { .. }
            | PageAction::ReloadTab { .. }
            | PageAction::DismissUninstalledTabs
            | PageAction::SelectBarItem { .. }
            | PageAction::AddBarItem { .. }
            | PageAction::RemoveBarItem { .. }
            | PageAction::MoveBarItem { .. }) => scope.pages.dispatch(action),
        }
    }
}

fn is_shared_page(page: &wonton_protocol::PlacedTab) -> bool {
    matches!(
        page,
        wonton_protocol::PlacedTab::Page {
            tab: wonton_protocol::TabRef::SharedApp { .. },
        } | wonton_protocol::PlacedTab::Content {
            tab: wonton_protocol::TabRef::SharedApp { .. },
        }
    )
}
