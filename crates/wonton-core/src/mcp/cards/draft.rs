use std::time::Duration;

use wonton_l10n::Arg;
use wonton_protocol::{Answer, CardChoice, CardLine, SecretInput, SettingsForm};

use crate::l10n;
use crate::plugin::languages::Languages;

/// 还没编号、没定到期时间的卡片内容。
pub struct Draft {
    pub title: String,
    pub lines: Vec<CardLine>,
    pub choices: Vec<CardChoice>,
    /// 这张卡片能打开放行时段时，时段管哪个插件。
    pub scope: Option<String>,
    /// 卡片关于哪个插件：壳用它画“打开”和“放到底栏”。
    pub plugin_id: Option<String>,
    /// 卡片要主人填的密钥（ADR-0064）；不填密钥的卡片是空的。
    pub secret_inputs: Vec<SecretInput>,
    /// 卡片要主人填的设置（ADR-0077）；没有设置的应用为空。
    pub settings: Option<SettingsForm>,
    pub category: Option<wonton_protocol::ConfirmationCategory>,
    /// Raw permission categories and risks disclosed before execution.
    pub permissions: Vec<wonton_protocol::PermissionLine>,
    /// Host device choices; IDs are submitted explicitly by the owner.
    pub devices: Vec<wonton_protocol::PluginDevice>,
}

impl Draft {
    /// 加上“N 分钟内都允许”，放在拒绝前面。核心自己的工具不走这里（ADR-0024）。
    #[must_use]
    pub fn with_window(mut self, plugin: &str, length: Duration, langs: &Languages) -> Self {
        let secs = length.as_secs();
        let label = if secs.is_multiple_of(60) {
            l10n::text(
                langs,
                "chat-card-window-minutes",
                &[("minutes", Arg::from(secs / 60))],
            )
        } else {
            l10n::text(
                langs,
                "chat-card-window-seconds",
                &[("secs", Arg::from(secs))],
            )
        };
        let at = self.choices.len().saturating_sub(1);
        self.choices.insert(
            at,
            CardChoice {
                answer: Answer::AllowWindow,
                label,
                choice_id: None,
            },
        );
        self.scope = Some(plugin.to_owned());
        self
    }
}

pub(super) fn choices(approve: &str, reject: &str) -> Vec<CardChoice> {
    vec![
        CardChoice {
            answer: Answer::Approve,
            label: approve.to_owned(),
            choice_id: None,
        },
        CardChoice {
            answer: Answer::Reject,
            label: reject.to_owned(),
            choice_id: None,
        },
    ]
}
