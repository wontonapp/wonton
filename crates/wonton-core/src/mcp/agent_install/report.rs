//! 给 Agent 的回话：结果 JSON、卡片抬头与行、安装失败的原因。

use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::Value;

use super::super::agent_cards::installed_outcome;
use super::super::cards;
use super::super::{Bus, Outcome};
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::{InstallError, PluginId, PluginPackage, PluginView};
use wonton_protocol::{CardLine, PluginWriter};

pub(super) fn result(value: &Value) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(value.to_string())])
}

/// 更新卡片顶上的一句话和要列的行：接手（#817）、权限变宽、有风险、每次都问，各说各的。
pub(super) fn update_header(
    adopt: bool,
    widened: &[CardLine],
    risky: bool,
    requester: &str,
    package: &PluginPackage,
    langs: &Languages,
    quiet_updates: bool,
) -> (String, Vec<CardLine>) {
    if adopt {
        let mut lines = vec![cards::line(l10n::text(
            langs,
            "chat-card-update-adopt-replace",
            &[],
        ))];
        if quiet_updates {
            lines.push(cards::line(l10n::text(
                langs,
                "chat-card-agent-ask-again",
                &[("requester", requester.into())],
            )));
        }
        lines.extend(widened.iter().cloned());
        (
            l10n::text(
                langs,
                "chat-card-update-header-adopt",
                &[("requester", requester.into())],
            ),
            lines,
        )
    } else if !widened.is_empty() {
        (
            l10n::text(langs, "chat-card-update-header-added", &[]),
            widened.to_vec(),
        )
    } else if risky {
        (
            l10n::text(langs, "chat-card-update-header-risky", &[]),
            cards::risky_lines(package, langs),
        )
    } else if !quiet_updates {
        (
            l10n::text(
                langs,
                if package.manifest.permissions.is_empty() {
                    "chat-card-no-permissions"
                } else {
                    "chat-card-permissions-header"
                },
                &[],
            ),
            cards::permission_lines(&package.manifest, langs),
        )
    } else {
        (
            l10n::text(langs, "chat-card-update-header-ask-every", &[]),
            Vec::new(),
        )
    }
}

/// 依赖安装结果换 Agent 能读的输出：成功记下归属（给了 `writer` 时），失败按类别写原因。
pub(super) fn install_result_outcome(
    bus: &Bus,
    id: &PluginId,
    installed: Result<PluginView, InstallError>,
    writer: Option<PluginWriter>,
    langs: &Languages,
) -> Outcome {
    match installed {
        Ok(view) => {
            // 归属没记下来时更新就装不上，如实告诉 Agent。
            let note = match writer.map(|writer| bus.plugins.set_writer(id, Some(writer))) {
                None | Some(Ok(())) => None,
                Some(Err(e)) => {
                    tracing::error!(plugin = %id, error = %e, "记插件的归属失败");
                    Some(l10n::text(
                        langs,
                        "chat-install-note-writer",
                        &[("error", e.to_string().into())],
                    ))
                }
            };
            installed_outcome(&view, note, langs)
        }
        Err(e) => Outcome::failed(
            e.kind(),
            l10n::text(
                langs,
                "chat-install-failed-id",
                &[
                    ("id", id.as_str().into()),
                    ("kind", e.kind().into()),
                    ("error", e.to_string().into()),
                ],
            ),
        ),
    }
}
