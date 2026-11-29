use std::collections::HashSet;

use crate::inbox::{
    ChoicePayload, InboxOption, InboxQuestion, MAX_INBOX_HEADER_CHARS,
    MAX_INBOX_OPTION_DESCRIPTION_CHARS, MAX_INBOX_OPTION_LABEL_CHARS, MAX_INBOX_OPTIONS,
    MAX_INBOX_QUESTION_CHARS, MAX_INBOX_QUESTIONS, MIN_INBOX_OPTIONS,
};

use super::error::{InboxInvalid, Invalid, long, many, present};
use super::id::validate_action_id;

/// 校验一个问题卡载荷：1–4 题、题 id 唯一、每题 0 或 2–4 个选项。
pub fn validate_choice(payload: &ChoicePayload) -> Result<(), InboxInvalid> {
    if payload.questions.is_empty() {
        return Err(Invalid::field("payload.questions", "至少 1 题"));
    }
    many(
        "payload.questions",
        payload.questions.len(),
        MAX_INBOX_QUESTIONS,
    )?;
    let mut ids = HashSet::new();
    for question in &payload.questions {
        validate_question(question)?;
        if !ids.insert(question.id.as_str()) {
            return Err(InboxInvalid::Duplicate {
                field: "payload.questions".to_owned(),
                id: question.id.clone(),
            });
        }
    }
    Ok(())
}

fn validate_question(question: &InboxQuestion) -> Result<(), InboxInvalid> {
    present("questions.id", &question.id)?;
    validate_action_id("questions.id", &question.id)?;
    present("questions.header", &question.header)?;
    long("questions.header", &question.header, MAX_INBOX_HEADER_CHARS)?;
    present("questions.question", &question.question)?;
    long(
        "questions.question",
        &question.question,
        MAX_INBOX_QUESTION_CHARS,
    )?;
    if !question.options.is_empty() {
        if question.options.len() < MIN_INBOX_OPTIONS {
            return Err(Invalid::field(
                "questions.options",
                "有选项时至少 2 个；只有一个选项时用 0 个选项加自由输入",
            ));
        }
        many(
            "questions.options",
            question.options.len(),
            MAX_INBOX_OPTIONS,
        )?;
    }
    let mut ids = HashSet::new();
    for option in &question.options {
        validate_option(option)?;
        if !ids.insert(option.id.as_str()) {
            return Err(InboxInvalid::Duplicate {
                field: "questions.options".to_owned(),
                id: option.id.clone(),
            });
        }
    }
    Ok(())
}

fn validate_option(option: &InboxOption) -> Result<(), InboxInvalid> {
    present("options.id", &option.id)?;
    validate_action_id("options.id", &option.id)?;
    present("options.label", &option.label)?;
    long("options.label", &option.label, MAX_INBOX_OPTION_LABEL_CHARS)?;
    if let Some(description) = &option.description {
        long(
            "options.description",
            description,
            MAX_INBOX_OPTION_DESCRIPTION_CHARS,
        )?;
    }
    if let Some(preview) = &option.preview
        && preview.len() > 4096
    {
        return Err(InboxInvalid::TooLong {
            field: "options.preview".to_owned(),
            actual: preview.len(),
            max: 4096,
        });
    }
    Ok(())
}
