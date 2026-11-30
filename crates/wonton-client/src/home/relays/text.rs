//! 给主人看的文案和对应的错误类别。

use wonton_l10n::l10n;
use wonton_protocol::CoreError;

use crate::l10n::{CATALOG, language};

pub(crate) fn not_ready(key: &str) -> CoreError {
    CoreError::NotReady {
        reason: l10n_text(key),
    }
}

pub(crate) fn invalid(key: &str, value: impl Into<String>) -> CoreError {
    CoreError::InvalidInput {
        reason: l10n_text_with(key, "value", value.into()),
    }
}

pub(crate) fn l10n_text(key: &str) -> String {
    l10n!(CATALOG, language(), key)
}

pub(crate) fn l10n_text_with(key: &str, name: &str, value: String) -> String {
    match name {
        "reason" => l10n!(CATALOG, language(), key, reason = value),
        "value" => l10n!(CATALOG, language(), key, value = value),
        _ => unreachable!("relays strings use reason or value"),
    }
}
