//! Bot 的个人资料操作：名字、头像和资料问题都交给聊天作用域。

use wonton_protocol::BotAction;

use super::super::*;

impl ClientCore {
    pub(super) fn bot_action(&self, scope: &Scope, action: BotAction) -> Result<(), CoreError> {
        match action {
            BotAction::SetBotName { plugin_id, name } => scope.chat.set_bot_name(plugin_id, name),
            BotAction::SetBotAvatar {
                plugin_id,
                state,
                upload,
            } => scope.chat.set_bot_avatar(plugin_id, state, upload),
            BotAction::ClearBotAvatar { plugin_id, state } => {
                scope.chat.clear_bot_avatar(plugin_id, state)
            }
            BotAction::DismissBotProfileProblem { plugin_id } => {
                scope.chat.dismiss_bot_profile_problem(&plugin_id);
                Ok(())
            }
            // 云朵的合成和写入不在这个核心里：如实报没就绪，不静默当成功。
            BotAction::SetBotCloud { .. } | BotAction::SetBotCloudPart { .. } => {
                Err(CoreError::NotReady {
                    reason: "bot cloud avatars are not wired yet".into(),
                })
            }
        }
    }
}
