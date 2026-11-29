use crate::inbox::{
    InboxItem, InboxPayload, InboxStatus, InboxType, MAX_INBOX_BODY_CHARS, MAX_INBOX_CAPTION_CHARS,
    MAX_INBOX_DEDUPE_KEY_CHARS, MAX_INBOX_DISPLAY_NAME_CHARS, MAX_INBOX_QUESTION_CHARS,
    MAX_INBOX_SENDER_ID_CHARS, MAX_INBOX_SUMMARY_CHARS, MAX_INBOX_TITLE_CHARS,
};

use super::action::validate_actions;
use super::choice::validate_choice;
use super::confirm::validate_confirm;
use super::error::{InboxInvalid, Invalid, long, present};
use super::id::validate_id;
use super::network::{validate_link, validate_network_domains, validate_resource_uri};

/// 校验一整条条目：类型和载荷一致、公共字段、各类载荷的上限和形状。
pub fn validate_item(item: &InboxItem) -> Result<(), InboxInvalid> {
    validate_id("id", &item.id)?;
    let prefix = item.id.chars().next().unwrap_or('?');
    if let Some(kind) = InboxType::from_prefix(prefix)
        && kind != item.kind
    {
        return Err(InboxInvalid::Mismatch {
            field: "id 前缀和 type 不一致".to_owned(),
        });
    }
    present("title", &item.title)?;
    long("title", &item.title, MAX_INBOX_TITLE_CHARS)?;
    long("body", &item.body, MAX_INBOX_BODY_CHARS)?;
    present("sender.id", &item.sender.id)?;
    long("sender.id", &item.sender.id, MAX_INBOX_SENDER_ID_CHARS)?;
    present("sender.display_name", &item.sender.display_name)?;
    long(
        "sender.display_name",
        &item.sender.display_name,
        MAX_INBOX_DISPLAY_NAME_CHARS,
    )?;
    if let Some(key) = &item.dedupe_key {
        long("dedupe_key", key, MAX_INBOX_DEDUPE_KEY_CHARS)?;
    }
    if let Some(progress) = item.progress
        && !(0.0..=1.0).contains(&progress)
    {
        return Err(InboxInvalid::Invalid {
            field: "progress".to_owned(),
            value: progress.to_string(),
            reason: "必须在 0 和 1 之间".to_owned(),
        });
    }
    match (&item.kind, &item.payload) {
        (InboxType::Choice, InboxPayload::Choice(payload)) => validate_choice(payload),
        (InboxType::Page, InboxPayload::Page(payload)) => {
            present("payload.caption", &payload.caption)?;
            long("payload.caption", &payload.caption, MAX_INBOX_CAPTION_CHARS)?;
            let present_sources = usize::from(payload.resource_uri.is_some())
                + usize::from(payload.file_id.is_some());
            if present_sources != 1 {
                return Err(InboxInvalid::Invalid {
                    field: "payload.resource_uri".to_owned(),
                    value: format!("{present_sources} 个来源"),
                    reason: "resource_uri 和 file_id 必须二选一".to_owned(),
                });
            }
            if let Some(uri) = &payload.resource_uri {
                validate_resource_uri(uri)?;
            }
            validate_network_domains(&payload.network_domains)?;
            validate_actions(&payload.actions)?;
            Ok(())
        }
        (InboxType::Recap, InboxPayload::Recap(payload)) => {
            present("payload.summary", &payload.summary)?;
            long("payload.summary", &payload.summary, MAX_INBOX_SUMMARY_CHARS)?;
            if let Some(question) = &payload.question {
                present("payload.question", question)?;
                long("payload.question", question, MAX_INBOX_QUESTION_CHARS)?;
            }
            validate_actions(&payload.actions)?;
            if !(1..=2).contains(&payload.actions.len()) {
                return Err(Invalid::field("payload.actions", "要有 1–2 个动作"));
            }
            Ok(())
        }
        (InboxType::Confirm, InboxPayload::Confirm(payload)) => validate_confirm(payload),
        (InboxType::Notice, InboxPayload::Notice(payload)) => {
            present("payload.title", &payload.title)?;
            long("payload.title", &payload.title, MAX_INBOX_TITLE_CHARS)?;
            present("payload.body", &payload.body)?;
            long("payload.body", &payload.body, MAX_INBOX_BODY_CHARS)?;
            if let Some(link) = &payload.link {
                validate_link(link)?;
            }
            if let Some(action) = &payload.action {
                validate_actions(std::slice::from_ref(action))?;
            }
            Ok(())
        }
        (InboxType::Other, InboxPayload::Other(_)) => Ok(()),
        (kind, payload) => Err(InboxInvalid::Mismatch {
            field: format!("{kind:?} 的条目的载荷是 {:?}", payload.kind()),
        }),
    }
}

/// 判断一条条目是不是还没处理、可以答的结构。
#[must_use]
pub fn answerable(item: &InboxItem) -> bool {
    matches!(item.status, InboxStatus::Pending) && !matches!(item.payload, InboxPayload::Other(_))
}
