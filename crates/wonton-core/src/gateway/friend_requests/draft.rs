use wonton_protocol::{Answer, CardChoice, CardLine};

use super::super::Gateway;
use super::form::display_name;
use crate::l10n;
use crate::mcp::Draft;
use crate::plugin::languages::Languages;

/// 管理员卡片：第一行是发起人的 ID（总线加的），正文说想加谁。
pub(super) fn draft(gateway: &Gateway, langs: &Languages, target: &str) -> Draft {
    Draft {
        title: l10n::text(langs, "gateway-friend-request-card-title", &[]),
        lines: vec![CardLine {
            text: l10n::text(
                langs,
                "gateway-friend-request-card-to",
                &[("target", display_name(gateway, target).as_str().into())],
            ),
            emphasis: false,
        }],
        choices: vec![
            CardChoice {
                answer: Answer::Approve,
                label: l10n::text(langs, "chat-choice-allow", &[]),
                choice_id: None,
            },
            CardChoice {
                answer: Answer::Reject,
                label: l10n::text(langs, "chat-choice-deny", &[]),
                choice_id: None,
            },
        ],
        scope: None,
        plugin_id: None,
        secret_inputs: Vec::new(),
        settings: None,
        category: None,
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}
