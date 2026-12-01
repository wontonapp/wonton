//! 聊天操作的分发：问 Agent 要把引导里定下的默认 Bot 一起交给聊天作用域，其余原样转过去。

use wonton_protocol::{ChatAction, DefaultBotVisibility};

use crate::chat::ask::{AskRequest, DefaultBot};

use super::super::*;

impl ClientCore {
    pub(super) fn chat_action(&self, scope: &Scope, action: ChatAction) -> Result<(), CoreError> {
        match action {
            ChatAction::AskAgent {
                text,
                room_id,
                request_id,
            } => {
                let onboarding = scope.onboarding.view();
                let default = match (
                    onboarding.default_bot_user_id.as_deref(),
                    onboarding.default_bot_visibility,
                ) {
                    (Some(bot), Some(DefaultBotVisibility::Visible)) => bot
                        .parse()
                        .map(DefaultBot::Visible)
                        .unwrap_or(DefaultBot::Unknown),
                    (_, Some(DefaultBotVisibility::Absent)) => DefaultBot::Absent,
                    _ => DefaultBot::Unknown,
                };
                scope.chat.ask(
                    AskRequest {
                        text,
                        room_id,
                        request_id,
                    },
                    default,
                )
            }
            ChatAction::DismissChatProblem => scope.chat.dispatch(ChatAction::DismissChatProblem),
            ChatAction::SkipKeyHandoff => scope.chat.skip_key_handoff(),
            action @ (ChatAction::JoinRoom { .. }
            | ChatAction::LeaveRoom { .. }
            | ChatAction::StartDirectChat { .. }
            | ChatAction::AnswerAgentChoice { .. }
            | ChatAction::ResetRecovery
            | ChatAction::ConfirmRecoveryKeySaved
            | ChatAction::RecoverEncryption { .. }
            | ChatAction::StartDeviceVerification
            | ChatAction::AcceptDeviceVerification { .. }
            | ChatAction::ConfirmVerification { .. }
            | ChatAction::DenyVerification { .. }
            | ChatAction::CancelDeviceVerification { .. }
            | ChatAction::CheckReady
            | ChatAction::AnswerConfirmation { .. }
            | ChatAction::StopConfirmationWindow { .. }
            | ChatAction::RetryConfirmations
            | ChatAction::SetChatLayout { .. }) => scope.chat.dispatch(action),
        }
    }
}
