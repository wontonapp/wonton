use std::collections::HashSet;

use crate::inbox::{
    ChoicePayload, ConfirmAction, ConfirmPayload, InboxAction, InboxAnswerAction, InboxAnswerInput,
    InboxItem, InboxPayload, InboxQuestion, MAX_INBOX_COMMENT_CHARS, MAX_INBOX_NOTE_CHARS,
    MAX_INBOX_OTHER_CHARS, MAX_INBOX_QUESTIONS,
};

use super::error::{InboxInvalid, Invalid, long, many, present};
use super::id::validate_action_id;

/// 校验客户端提交的答案：形状、上限、幂等键。
pub fn validate_answer_input(input: &InboxAnswerInput) -> Result<(), InboxInvalid> {
    if input.answer_id.is_empty()
        || input.answer_id.len() > 64
        || !input
            .answer_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(Invalid::field("answer_id", "要 1–64 个字母、数字、_ 或 -"));
    }
    many("answers", input.answers.len(), MAX_INBOX_QUESTIONS)?;
    if let Some(comment) = &input.comment {
        long("comment", comment, MAX_INBOX_COMMENT_CHARS)?;
    }
    if let Some(action_id) = &input.action_id {
        validate_action_id("action_id", action_id)?;
    }
    let mut ids = HashSet::new();
    for answer in &input.answers {
        present("answers.question_id", &answer.question_id)?;
        if !ids.insert(answer.question_id.as_str()) {
            return Err(InboxInvalid::Duplicate {
                field: "answers".to_owned(),
                id: answer.question_id.clone(),
            });
        }
        for selected in &answer.selected {
            present("answers.selected", selected)?;
        }
        if let Some(other) = &answer.other {
            long("answers.other", other, MAX_INBOX_OTHER_CHARS)?;
        }
        if let Some(note) = &answer.note {
            long("answers.note", note, MAX_INBOX_NOTE_CHARS)?;
        }
    }
    Ok(())
}

/// 校验答案和条目对得上：题目 id、选项 id、单选/多选、必答、动作 id。
pub fn validate_answer(item: &InboxItem, input: &InboxAnswerInput) -> Result<(), InboxInvalid> {
    validate_answer_input(input)?;
    match &item.payload {
        InboxPayload::Choice(payload) => validate_choice_answer(payload, input),
        InboxPayload::Page(payload) => validate_action_answer(&payload.actions, input, true),
        InboxPayload::Recap(payload) => {
            if payload.question.is_some() {
                validate_action_answer(&payload.actions, input, true)
            } else {
                validate_action_answer(&payload.actions, input, false)
            }
        }
        InboxPayload::Notice(payload) => {
            if let Some(action) = &payload.action {
                validate_action_answer(std::slice::from_ref(action), input, false)
            } else if input.action == InboxAnswerAction::Acknowledge {
                Ok(())
            } else {
                Err(Invalid::field("action", "这条通知只有知道了"))
            }
        }
        InboxPayload::Confirm(payload) => validate_confirm_answer(payload, input),
        InboxPayload::Other(_) => Ok(()),
    }
}

fn validate_choice_answer(
    payload: &ChoicePayload,
    input: &InboxAnswerInput,
) -> Result<(), InboxInvalid> {
    match input.action {
        InboxAnswerAction::Decline => return Ok(()),
        InboxAnswerAction::Submit => {}
        other => {
            return Err(Invalid::field(
                "action",
                &format!("问题卡只收 submit 或 decline，收到 {other:?}"),
            ));
        }
    }
    let by_id: std::collections::HashMap<&str, &InboxQuestion> = payload
        .questions
        .iter()
        .map(|question| (question.id.as_str(), question))
        .collect();
    for answer in &input.answers {
        let Some(question) = by_id.get(answer.question_id.as_str()) else {
            return Err(Invalid::field("answers", "题目不在这张卡里"));
        };
        if answer.skipped {
            if !question.skippable {
                return Err(Invalid::field("answers.skipped", "这题不能跳过"));
            }
            continue;
        }
        if answer.note.is_some() && !question.note_enabled {
            return Err(Invalid::field("answers.note", "这题不收备注"));
        }
        if question.options.is_empty() {
            if !answer.selected.is_empty() && !question.multi_select && answer.selected.len() > 1 {
                return Err(Invalid::field("answers.selected", "单选最多一项"));
            }
            continue;
        }
        if answer.selected.is_empty() && answer.other.is_none() {
            return Err(Invalid::field("answers", "必答的题要选一项或写“其他”"));
        }
        if !question.multi_select && answer.selected.len() > 1 {
            return Err(Invalid::field("answers.selected", "单选最多一项"));
        }
        let options: HashSet<&str> = question.options.iter().map(|o| o.id.as_str()).collect();
        for selected in &answer.selected {
            if !options.contains(selected.as_str()) {
                return Err(Invalid::field("answers.selected", "选项不在这道题里"));
            }
        }
    }
    for question in &payload.questions {
        if question.skippable {
            continue;
        }
        if !input.answers.iter().any(|a| a.question_id == question.id) {
            return Err(Invalid::field("answers", "必答的题没有答"));
        }
    }
    Ok(())
}

fn validate_action_answer(
    actions: &[InboxAction],
    input: &InboxAnswerInput,
    require_action: bool,
) -> Result<(), InboxInvalid> {
    if input.action == InboxAnswerAction::Acknowledge {
        if require_action && !actions.is_empty() {
            return Err(Invalid::field("action", "有动作时不能只知道了"));
        }
        return Ok(());
    }
    match input.action {
        InboxAnswerAction::Action | InboxAnswerAction::Submit => {}
        other => {
            return Err(Invalid::field(
                "action",
                &format!("这一条只收 action 或 acknowledge，收到 {other:?}"),
            ));
        }
    }
    let Some(action_id) = &input.action_id else {
        return Err(Invalid::field("action_id", "要带 action_id"));
    };
    let Some(action) = actions.iter().find(|action| &action.id == action_id) else {
        return Err(Invalid::field("action_id", "动作不在这条里"));
    };
    if action.requires_comment
        && input
            .comment
            .as_deref()
            .map(str::trim)
            .unwrap_or_default()
            .is_empty()
    {
        return Err(Invalid::field("comment", "这个动作要写备注"));
    }
    Ok(())
}

fn validate_confirm_answer(
    payload: &ConfirmPayload,
    input: &InboxAnswerInput,
) -> Result<(), InboxInvalid> {
    let needed = match input.action {
        InboxAnswerAction::Approve => Some(ConfirmAction::Approve),
        InboxAnswerAction::Deny => Some(ConfirmAction::Deny),
        InboxAnswerAction::Session => Some(ConfirmAction::Session),
        InboxAnswerAction::Always => Some(ConfirmAction::Always),
        other => {
            return Err(Invalid::field(
                "action",
                &format!("确认只收 approve、deny、session、always，收到 {other:?}"),
            ));
        }
    };
    if !payload
        .choices
        .iter()
        .any(|choice| Some(choice.action) == needed)
    {
        return Err(Invalid::field("action", "发送方没给这一档"));
    }
    Ok(())
}
