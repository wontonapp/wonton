//! 确认卡片：权限、投影成条目、把作答映射回卡片选项。

use super::super::Gateway;
use wonton_protocol::inbox::InboxAnswerInput;
use wonton_protocol::{Answer, InboxAnswerAction, InboxItem};

pub(super) fn is_admin(gateway: &Gateway, viewer: &str) -> bool {
    let owner = gateway.owner.username();
    viewer == owner
        || gateway
            .mcp
            .as_ref()
            .is_some_and(|endpoint| endpoint.bus.plugin_admins().iter().any(|a| a == viewer))
}

pub(super) fn confirm_item(
    gateway: &Gateway,
    card: wonton_protocol::ConfirmationCard,
    keeper: &str,
    now: u64,
) -> InboxItem {
    let _ = gateway;
    crate::inbox::project_confirmation(&card, Some(keeper), now)
}

pub(super) fn card_allowed_for(
    gateway: &Gateway,
    card: &wonton_protocol::ConfirmationCard,
    viewer: &str,
) -> bool {
    match card.audience {
        wonton_protocol::CardAudience::Admins => is_admin(gateway, viewer),
        _ => true,
    }
}

pub(super) fn confirm_answer_of(
    card: &wonton_protocol::ConfirmationCard,
    input: &InboxAnswerInput,
) -> Option<(Answer, Option<String>)> {
    let choice = match input.action {
        InboxAnswerAction::Approve | InboxAnswerAction::Submit => {
            card.choices.iter().find(|choice| {
                matches!(
                    choice.answer,
                    Answer::Approve | Answer::ApproveWider | Answer::AllowWindow
                )
            })
        }
        InboxAnswerAction::Deny | InboxAnswerAction::Decline => card
            .choices
            .iter()
            .find(|choice| matches!(choice.answer, Answer::Reject)),
        InboxAnswerAction::Session => card
            .choices
            .iter()
            .find(|choice| choice.choice_id.as_deref() == Some("session")),
        InboxAnswerAction::Always => card
            .choices
            .iter()
            .find(|choice| choice.choice_id.as_deref() == Some("always")),
        InboxAnswerAction::Action => input.action_id.as_deref().and_then(|id| {
            card.choices
                .iter()
                .find(|choice| choice.choice_id.as_deref() == Some(id))
        }),
        InboxAnswerAction::Acknowledge | InboxAnswerAction::Other => None,
    }?;
    let answer = match choice.answer {
        Answer::Reject => Answer::Reject,
        _ => Answer::Approve,
    };
    Some((answer, choice.choice_id.clone()))
}
