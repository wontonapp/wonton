use std::collections::HashSet;

use crate::inbox::{
    InboxAction, InboxActionStyle, MAX_INBOX_ACTION_LABEL_CHARS, MAX_INBOX_ACTIONS,
};

use super::error::{InboxInvalid, Invalid, long, many, present};
use super::id::validate_action_id;

pub(super) fn validate_actions(actions: &[InboxAction]) -> Result<(), InboxInvalid> {
    many("actions", actions.len(), MAX_INBOX_ACTIONS)?;
    let mut ids = HashSet::new();
    for action in actions {
        validate_action_id("actions.id", &action.id)?;
        if !ids.insert(action.id.as_str()) {
            return Err(InboxInvalid::Duplicate {
                field: "actions".to_owned(),
                id: action.id.clone(),
            });
        }
        present("actions.label", &action.label)?;
        long("actions.label", &action.label, MAX_INBOX_ACTION_LABEL_CHARS)?;
        if matches!(action.style, InboxActionStyle::Other) {
            return Err(Invalid::field("actions.style", "未知样式"));
        }
    }
    Ok(())
}
