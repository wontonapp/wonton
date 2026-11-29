use serde_json::Value;
use wonton_protocol::CardLine;

use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::LocalizedText;

/// 显示用的文字：优先中文。
pub fn text(localized: &LocalizedText) -> String {
    ["zh", "en"]
        .iter()
        .find_map(|lang| localized.get(*lang))
        .or_else(|| localized.values().next())
        .cloned()
        .unwrap_or_default()
}

pub(crate) fn line(text: impl Into<String>) -> CardLine {
    CardLine {
        text: text.into(),
        emphasis: false,
    }
}

pub(crate) fn emphasized(text: impl Into<String>) -> CardLine {
    CardLine {
        text: text.into(),
        emphasis: true,
    }
}

pub(super) fn arguments_line(arguments: &Value, langs: &Languages) -> CardLine {
    const MAX: usize = 600;
    let mut args = arguments.to_string();
    if args.len() > MAX {
        let cut = (0..=MAX)
            .rev()
            .find(|&i| args.is_char_boundary(i))
            .unwrap_or(0);
        args.truncate(cut);
        args.push('…');
    }
    line(l10n::text(
        langs,
        "chat-card-args",
        &[("args", args.into())],
    ))
}
