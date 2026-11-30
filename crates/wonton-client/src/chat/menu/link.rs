//! 按打开着的房间里的菜单找消息：转发、撤回、编辑的入口。

use wonton_l10n::l10n;
use wonton_matrix::OwnedEventId;
use wonton_protocol::{CoreError, MessageAction};

use super::super::{ChatLink, TimelineKey, invalid, lock};
use crate::l10n::{CATALOG, language};

impl ChatLink {
    /// 打开着的房间里 `item_id` 那条消息的事件 ID，要求它现在的菜单里有 `wanted`。房间没订阅时间线是未就绪，
    /// 没有这一条或菜单里没有这一项是输入非法。
    pub(in crate::chat) fn menu_event(
        &self,
        key: &TimelineKey,
        item_id: &str,
        wanted: impl Fn(&MessageAction) -> bool,
    ) -> Result<OwnedEventId, CoreError> {
        let open = lock(&self.open);
        if open.get(key).is_none() {
            return Err(self.not_subscribed(key));
        }
        let event_id = open
            .matching(key)
            .filter_map(|timeline| timeline.menus.upgrade())
            .find_map(|menus| lock(&menus).event_with(item_id, &wanted));
        event_id.ok_or_else(|| {
            invalid(&l10n!(
                CATALOG,
                language(),
                "chat-message-action-unavailable"
            ))
        })
    }

    /// 这条消息的编辑目标和正文；房间没订阅是未就绪，菜单里没有编辑是输入非法。
    pub(in crate::chat) fn menu_edit(
        &self,
        key: &TimelineKey,
        item_id: &str,
    ) -> Result<(OwnedEventId, String), CoreError> {
        let open = lock(&self.open);
        if open.get(key).is_none() {
            return Err(self.not_subscribed(key));
        }
        let found = open
            .matching(key)
            .filter_map(|timeline| timeline.menus.upgrade())
            .find_map(|menus| lock(&menus).edit_of(item_id));
        found.ok_or_else(|| {
            invalid(&l10n!(
                CATALOG,
                language(),
                "chat-message-action-unavailable"
            ))
        })
    }
}
