use super::catalog::lookup;
use crate::l10n::text;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::ManifestError;

/// 能力名转成注入变量里的名字段：转大写，非字母数字换成 `_`（ADR-0053）。
pub fn variable_stem(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// 注入给使用方的地址变量，如 `WONTON_MODELS_URL`。
pub fn var_url(name: &str) -> String {
    format!("WONTON_{}_URL", variable_stem(name))
}

/// 注入给使用方的凭据变量，如 `WONTON_MODELS_KEY`（提供方声明了 `credentials` 时）。
pub fn var_key(name: &str) -> String {
    format!("WONTON_{}_KEY", variable_stem(name))
}

/// 使用方在插件网络里访问的内部别名，如 `models.wonton.internal`。
pub fn alias(name: &str) -> String {
    format!("{name}.wonton.internal")
}

/// 是不是第三方定义的能力名：`x-<作者>.<名字>`，作者和名字都是小写字母、数字、连字符（ADR-0053）。
pub fn is_third_party(name: &str) -> bool {
    let Some((author, capability)) = name
        .strip_prefix("x-")
        .and_then(|rest| rest.split_once('.'))
    else {
        return false;
    };
    is_label(author) && is_label(capability)
}

fn is_label(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// 能力名要么在表里，要么是合法的第三方名字；带 `x-` 但不合法的单说，别让主人误会要升级核心。
pub(super) fn check_name(name: &str, langs: &Languages) -> Result<(), ManifestError> {
    if lookup(name).is_some() || is_third_party(name) {
        return Ok(());
    }
    if name.starts_with("x-") {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-capability-third-party-format",
            &[("capability", name.into())],
        )));
    }
    Err(ManifestError::Invalid(text(
        langs,
        "plugin-capability-unknown",
        &[("capability", name.into())],
    )))
}
