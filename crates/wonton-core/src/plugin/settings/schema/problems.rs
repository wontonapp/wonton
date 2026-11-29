use serde_json::Value;

use wonton_protocol::{SettingsSchemaProblem, SettingsSchemaProblemKind};

use super::super::super::languages::Languages;
use super::super::super::manifest::LocalizedText;
use crate::l10n;

pub(super) fn root_problem(langs: &Languages, id: &'static str) -> SettingsSchemaProblem {
    SettingsSchemaProblem {
        name: None,
        kind: SettingsSchemaProblemKind::InvalidSchema,
        message: l10n::text(langs, id, &[]),
    }
}

pub(super) fn unsupported(
    langs: &Languages,
    name: Option<&str>,
    key: &str,
) -> SettingsSchemaProblem {
    SettingsSchemaProblem {
        name: name.map(str::to_owned),
        kind: SettingsSchemaProblemKind::UnsupportedKeyword,
        message: l10n::text(
            langs,
            "plugin-settings-schema-unsupported",
            &[("key", key.into())],
        ),
    }
}

pub(super) fn invalid_keyword(
    langs: &Languages,
    name: Option<&str>,
    id: &'static str,
) -> SettingsSchemaProblem {
    SettingsSchemaProblem {
        name: name.map(str::to_owned),
        kind: SettingsSchemaProblemKind::InvalidKeyword,
        message: l10n::text(langs, id, &[]),
    }
}

pub(super) fn localized(
    value: Option<&Value>,
    langs: &Languages,
    name: &str,
    kind: SettingsSchemaProblemKind,
    id: &'static str,
) -> Result<LocalizedText, SettingsSchemaProblem> {
    let Some(value) = value else {
        return Err(SettingsSchemaProblem {
            name: Some(name.to_owned()),
            kind,
            message: l10n::text(langs, id, &[]),
        });
    };
    let Some(map) = value.as_object() else {
        return Err(SettingsSchemaProblem {
            name: Some(name.to_owned()),
            kind: SettingsSchemaProblemKind::InvalidKeyword,
            message: l10n::text(langs, id, &[]),
        });
    };
    let mut text = LocalizedText::new();
    for (lang, value) in map {
        if let Some(value) = value.as_str() {
            text.insert(lang.clone(), value.to_owned());
        } else {
            text.insert(lang.clone(), String::new());
        }
    }
    if text.values().all(String::is_empty) {
        return Err(SettingsSchemaProblem {
            name: Some(name.to_owned()),
            kind: SettingsSchemaProblemKind::MissingTitle,
            message: l10n::text(langs, id, &[]),
        });
    }
    Ok(text)
}
