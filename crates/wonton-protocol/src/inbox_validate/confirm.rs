use crate::inbox::{
    ConfirmAction, ConfirmPayload, InboxRisk, MAX_INBOX_ACTION_LABEL_CHARS, MAX_INBOX_BODY_CHARS,
    MAX_INBOX_DETAIL_CHARS, MAX_INBOX_TITLE_CHARS,
};

use super::error::{InboxInvalid, Invalid, long, present};

pub(super) fn validate_confirm(payload: &ConfirmPayload) -> Result<(), InboxInvalid> {
    present("payload.title", &payload.title)?;
    long("payload.title", &payload.title, MAX_INBOX_TITLE_CHARS)?;
    present("payload.body", &payload.body)?;
    long("payload.body", &payload.body, MAX_INBOX_BODY_CHARS)?;
    if let Some(detail) = &payload.detail {
        long("payload.detail", detail, MAX_INBOX_DETAIL_CHARS)?;
    }
    if matches!(payload.risk, InboxRisk::Other) {
        return Err(Invalid::field("payload.risk", "未知风险档"));
    }
    if payload.choices.len() < 2 {
        return Err(Invalid::field("payload.choices", "至少同意和拒绝两档"));
    }
    let mut saw_approve = false;
    let mut saw_deny = false;
    for choice in &payload.choices {
        present("payload.choices.label", &choice.label)?;
        long(
            "payload.choices.label",
            &choice.label,
            MAX_INBOX_ACTION_LABEL_CHARS,
        )?;
        match choice.action {
            ConfirmAction::Approve => saw_approve = true,
            ConfirmAction::Deny => saw_deny = true,
            _ => {}
        }
    }
    if !saw_approve || !saw_deny {
        return Err(Invalid::field(
            "payload.choices",
            "必须同时有 approve 和 deny",
        ));
    }
    Ok(())
}
