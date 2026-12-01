//! 时间线操作：附件区那组交给输入框，其余交给聊天。

use wonton_protocol::TimelineAction;

use super::super::*;

impl ClientCore {
    pub(super) fn timeline_action(
        &self,
        scope: &Scope,
        action: TimelineAction,
    ) -> Result<(), CoreError> {
        if super::composer::is_composer_action(&action) {
            self.composer_action(scope, action)
        } else {
            scope.chat.timeline_action(action)
        }
    }
}
