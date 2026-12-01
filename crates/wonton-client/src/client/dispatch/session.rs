//! 会话列表：新建、选择和删除。

use wonton_protocol::SessionAction;

use super::super::*;

impl ClientCore {
    pub(super) fn session_action(&self, action: SessionAction) -> Result<(), CoreError> {
        match action {
            SessionAction::CreateSession { title } => {
                self.update_sessions(|store| store.create(&title))
            }
            SessionAction::SelectSession { session_id } => {
                self.update_sessions(|store| store.select(session_id))
            }
            SessionAction::DeleteSession { session_id } => {
                self.update_sessions(|store| store.delete(&session_id))
            }
        }
    }
}
