use wonton_protocol::{CardLine, SecretInput};

use super::draft::{Draft, choices};
use super::render::{image_lines, permission_lines};
use super::text::{emphasized, line, text};
use crate::l10n;
use crate::plugin::PluginPackage;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::Manifest;
use crate::plugin::manifest_widget;
use crate::plugin::privileges::{self, CapabilityRisk};
use crate::plugin::views::cross_origin_isolation_notice;

/// 安装插件。
pub fn install(
    requester: &str,
    manifest: &Manifest,
    secret_inputs: Vec<SecretInput>,
    langs: &Languages,
) -> Draft {
    let mut lines = vec![
        line(text(&manifest.description)),
        line(l10n::text(
            langs,
            "chat-card-version-official",
            &[("version", manifest.version.as_str().into())],
        )),
    ];
    if manifest.permissions.is_empty() {
        lines.push(line(l10n::text(langs, "chat-card-no-permissions", &[])));
    } else {
        lines.push(line(l10n::text(langs, "chat-card-permissions-header", &[])));
        lines.extend(permission_lines(manifest, langs));
    }
    lines.extend(manifest_widget::manifest_notices(manifest, langs));
    Draft {
        title: install_title(requester, manifest, langs),
        lines,
        choices: choices(
            &l10n::text(langs, "chat-choice-install", &[]),
            &l10n::text(langs, "chat-choice-deny-install", &[]),
        ),
        scope: None,
        plugin_id: Some(manifest.id.to_string()),
        secret_inputs,
        settings: None,
        category: None,
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}

/// 卡片标题里的应用名：清单里挑好的那种文字。
fn install_title(requester: &str, manifest: &Manifest, langs: &Languages) -> String {
    l10n::text(
        langs,
        "chat-card-install-title",
        &[
            ("requester", requester.into()),
            ("title", text(&manifest.title).into()),
        ],
    )
}

/// Agent 写的插件第一次装（ADR-0033）：未审核、全部权限和镜像；只有允许静默更新才说明以后不再问。
pub fn agent_install(
    requester: &str,
    package: &PluginPackage,
    secret_inputs: Vec<SecretInput>,
    quiet_updates: bool,
    langs: &Languages,
) -> Draft {
    let manifest = &package.manifest;
    let mut lines = vec![
        emphasized(l10n::text(
            langs,
            "chat-card-agent-source",
            &[("requester", requester.into())],
        )),
        line(text(&manifest.description)),
        line(l10n::text(
            langs,
            "chat-card-version",
            &[("version", manifest.version.as_str().into())],
        )),
    ];
    lines.extend(image_lines(package, langs));
    if manifest.permissions.is_empty() {
        lines.push(line(l10n::text(langs, "chat-card-no-permissions", &[])));
    } else {
        lines.push(line(l10n::text(langs, "chat-card-permissions-header", &[])));
        lines.extend(permission_lines(manifest, langs));
    }
    lines.extend(cross_origin_isolation_notice(manifest, langs));
    lines.extend(manifest_widget::manifest_notices(manifest, langs));
    let always_asks = manifest.permissions.iter().any(|p| {
        matches!(
            privileges::risk(p),
            Some(CapabilityRisk::VeryHigh) | Some(CapabilityRisk::Highest)
        )
    });
    if quiet_updates && !always_asks {
        lines.push(line(l10n::text(
            langs,
            "chat-card-agent-ask-again",
            &[("requester", requester.into())],
        )));
    }
    Draft {
        title: install_title(requester, manifest, langs),
        lines,
        choices: choices(
            &l10n::text(langs, "chat-choice-install", &[]),
            &l10n::text(langs, "chat-choice-deny-install", &[]),
        ),
        scope: None,
        plugin_id: Some(manifest.id.to_string()),
        secret_inputs,
        settings: None,
        category: None,
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}

/// Agent 写的插件的更新：`header` 说这次为什么发卡片（新增了项、申请了很高或最高级、主人要求每次都问），`added` 是要给主人看的行（ADR-0033）。
pub fn agent_update(
    requester: &str,
    package: &PluginPackage,
    header: &str,
    added: &[CardLine],
    from: &str,
    secret_inputs: Vec<SecretInput>,
    langs: &Languages,
) -> Draft {
    let manifest = &package.manifest;
    let mut lines = vec![
        emphasized(l10n::text(
            langs,
            "chat-card-agent-source",
            &[("requester", requester.into())],
        )),
        line(l10n::text(
            langs,
            "chat-card-update-from",
            &[
                ("from", from.into()),
                ("to", manifest.version.as_str().into()),
            ],
        )),
        line(header),
    ];
    lines.extend_from_slice(added);
    if let Some(notice) = cross_origin_isolation_notice(manifest, langs)
        && !lines.contains(&notice)
    {
        lines.push(notice);
    }
    Draft {
        title: l10n::text(
            langs,
            "chat-card-update-title",
            &[
                ("requester", requester.into()),
                ("title", text(&manifest.title).into()),
            ],
        ),
        lines,
        choices: choices(
            &l10n::text(langs, "chat-choice-update", &[]),
            &l10n::text(langs, "chat-choice-deny-update", &[]),
        ),
        scope: None,
        plugin_id: Some(manifest.id.to_string()),
        secret_inputs,
        settings: None,
        category: None,
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}
