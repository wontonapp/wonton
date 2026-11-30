//! 明确不支持的字段、`network_mode` 取值和按语言给出的拒绝原因。

use super::super::languages::Languages;
use crate::l10n::text;

/// 服务级别明确不支持的字段：键和 [`plugin-install.ftl`](crate::l10n) 里的消息 ID。其余未知字段由
/// serde 的 `deny_unknown_fields` 拒绝。
const FORBIDDEN_SERVICE_KEYS: &[(&str, &str)] = &[
    ("ports", "plugin-install-compose-ports-forbidden"),
    ("networks", "plugin-install-compose-networks-forbidden"),
    (
        "container_name",
        "plugin-install-compose-container-name-forbidden",
    ),
    ("build", "plugin-install-compose-build-forbidden"),
    ("env_file", "plugin-install-compose-env-file-forbidden"),
    ("extends", "plugin-install-compose-extends-forbidden"),
    ("links", "plugin-install-compose-links-forbidden"),
    (
        "external_links",
        "plugin-install-compose-external-links-forbidden",
    ),
    (
        "volumes_from",
        "plugin-install-compose-volumes-from-forbidden",
    ),
];

/// 顶层明确不支持的字段：键和消息 ID。
const FORBIDDEN_TOP_KEYS: &[(&str, &str)] = &[
    ("networks", "plugin-install-compose-networks-forbidden"),
    ("secrets", "plugin-install-compose-top-secrets-forbidden"),
];

/// 服务级别明确不支持的字段的原因（按请求的语言）。
pub fn forbidden_service_key_reason(key: &str, langs: &Languages) -> Option<String> {
    forbidden_key_reason(FORBIDDEN_SERVICE_KEYS, key, langs)
}

/// 顶层明确不支持的字段的原因（按请求的语言）。
pub fn forbidden_top_key_reason(key: &str, langs: &Languages) -> Option<String> {
    forbidden_key_reason(FORBIDDEN_TOP_KEYS, key, langs)
}

fn forbidden_key_reason(table: &[(&str, &str)], key: &str, langs: &Languages) -> Option<String> {
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, id)| text(langs, id, &[]))
}

/// `network_mode` 接受 `none` 或声明权限后的 `host`，其余取值按原因拒绝。
pub fn network_mode_refusal(value: &str, langs: &Languages) -> String {
    match value {
        "host" => text(langs, "plugin-install-compose-network-host", &[]),
        _ => text(langs, "plugin-install-compose-network-mode", &[]),
    }
}

/// 顶层 `configs` 里明确不支持的字段：键和消息 ID。
const FORBIDDEN_CONFIG_KEYS: &[(&str, &str)] = &[
    (
        "external",
        "plugin-install-compose-config-external-forbidden",
    ),
    (
        "environment",
        "plugin-install-compose-config-environment-forbidden",
    ),
    ("name", "plugin-install-compose-config-name-forbidden"),
];

/// 顶层 `configs` 里明确不支持的字段的原因（按请求的语言）。
pub fn forbidden_config_key_reason(key: &str, langs: &Languages) -> Option<String> {
    forbidden_key_reason(FORBIDDEN_CONFIG_KEYS, key, langs)
}
