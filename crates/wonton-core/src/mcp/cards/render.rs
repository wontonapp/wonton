use std::collections::BTreeSet;

use wonton_protocol::{CardLine, PermissionRisk};

use super::draft::{Draft, choices};
use super::text::{emphasized, line, text};
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::Manifest;
use crate::plugin::manifest_widget;
use crate::plugin::store::InstalledRecord;
use crate::plugin::views::{cross_origin_isolation_notice, permission_line};
use crate::plugin::{PluginPackage, render};

/// 权限行：说明加风险醒目，有提示的权限（局域网端口、宿主网络、最高级）在下面带一行醒目的提示（ADR-0036 的三级提示，文字由 [`permission_line`] 给）。
pub(crate) fn permission_lines(manifest: &Manifest, langs: &Languages) -> Vec<CardLine> {
    let mut lines = Vec::new();
    for permission in &manifest.permissions {
        let line = permission_line(permission, langs);
        lines.push(CardLine {
            text: format!("· {}", line.text),
            emphasis: line.risk.is_some(),
        });
        if let Some(notice) = line.notice {
            lines.push(emphasized(notice));
        }
    }
    lines
}

/// 服务和镜像：镜像要按摘要固定，主人在卡片上就能看到要跑的是哪些。
pub(super) fn image_lines(package: &PluginPackage, langs: &Languages) -> Vec<CardLine> {
    match render::dry_run(package, langs) {
        Ok(plan) => plan
            .containers
            .iter()
            .map(|c| {
                line(l10n::text(
                    langs,
                    "chat-card-image",
                    &[
                        ("service", c.service.as_str().into()),
                        ("image", c.image.as_str().into()),
                    ],
                ))
            })
            .collect(),
        // 渲染不了的问题由校验和安装报，卡片上不放报错。
        Err(_) => Vec::new(),
    }
}

/// Agent 的更新比装着的宽出来的项（ADR-0033）：权限、局域网端口、GPU 服务和跨源隔离放宽；换镜像不算。共享文件夹的挂载来自 storage.share 权限，权限行已覆盖。
pub fn added_lines(
    record: &InstalledRecord,
    package: &PluginPackage,
    langs: &Languages,
) -> Vec<CardLine> {
    let manifest = &package.manifest;
    let mut lines = Vec::new();
    for permission in &manifest.permissions {
        if record
            .granted_permissions
            .iter()
            .any(|granted| granted == permission)
        {
            continue;
        }
        let line = permission_line(permission, langs);
        lines.push(CardLine {
            text: format!("· {}", line.text),
            emphasis: line.risk.is_some(),
        });
        if let Some(notice) = line.notice {
            lines.push(emphasized(notice));
        }
    }
    let old = PluginPackage::manifest_of(&record.source, &Languages::default()).ok();
    if !old
        .as_ref()
        .and_then(|manifest| manifest.webui.as_ref())
        .is_some_and(|webui| webui.cross_origin_isolated)
    {
        lines.extend(cross_origin_isolation_notice(manifest, langs));
    }
    lines.extend(manifest_widget::notices(
        manifest_widget::added(old.as_ref(), manifest)
            .iter()
            .map(|capability| manifest_widget::level(capability)),
        langs,
    ));
    let ports = |m: Option<&Manifest>| {
        m.and_then(|m| m.lan.as_ref())
            .map(|lan| lan.ports.iter().map(|p| p.key()).collect::<BTreeSet<_>>())
            .unwrap_or_default()
    };
    let added_ports: Vec<String> = ports(Some(manifest))
        .difference(&ports(old.as_ref()))
        .cloned()
        .collect();
    if !added_ports.is_empty() {
        lines.push(emphasized(l10n::text(
            langs,
            "chat-card-ports-added",
            &[("ports", l10n::list(langs, &added_ports).into())],
        )));
    }
    let services = |m: Option<&Manifest>| {
        m.and_then(|m| m.gpu.as_ref())
            .map(|gpu| gpu.services.iter().cloned().collect::<BTreeSet<_>>())
            .unwrap_or_default()
    };
    let added_gpu: Vec<String> = services(Some(manifest))
        .difference(&services(old.as_ref()))
        .cloned()
        .collect();
    if !added_gpu.is_empty() {
        lines.push(emphasized(l10n::text(
            langs,
            "chat-card-gpu-added",
            &[("services", l10n::list(langs, &added_gpu).into())],
        )));
    }
    lines
}

/// 很高和最高级的权限行：说明加提示，别的权限不列（ADR-0036 的三级提示）。
pub fn risky_lines(package: &PluginPackage, langs: &Languages) -> Vec<CardLine> {
    package
        .manifest
        .permissions
        .iter()
        .filter_map(|p| {
            let line = permission_line(p, langs);
            matches!(
                line.risk,
                Some(PermissionRisk::VeryHigh | PermissionRisk::Highest)
            )
            .then(|| {
                let mut lines = vec![CardLine {
                    text: format!("· {}", line.text),
                    emphasis: true,
                }];
                if let Some(notice) = line.notice {
                    lines.push(emphasized(notice));
                }
                lines
            })
        })
        .flatten()
        .collect()
}

/// 最高级的安装和更新要多点一步（ADR-0036）：第一张批准后再点这张，两张都同意才执行。提示文字用 [`permission_line`] 给的，写明代码会以本机 root 身份运行。
pub fn highest_confirm(package: &PluginPackage, langs: &Languages) -> Draft {
    let manifest = &package.manifest;
    let permissions = manifest
        .permissions
        .iter()
        .map(|permission| permission_line(permission, langs))
        .collect();
    highest_confirm_for(
        &text(&manifest.title),
        manifest.id.as_str(),
        permissions,
        langs,
    )
}

pub(crate) fn highest_confirm_for(
    title: &str,
    plugin_id: &str,
    permissions: Vec<wonton_protocol::PermissionLine>,
    langs: &Languages,
) -> Draft {
    let notice = permissions
        .iter()
        .find(|line| line.risk == Some(PermissionRisk::Highest))
        .and_then(|line| line.notice.clone())
        .unwrap_or_else(|| l10n::text(langs, "permission-notice-highest-risk", &[]));
    Draft {
        title: l10n::text(langs, "chat-card-highest-title", &[("title", title.into())]),
        lines: vec![
            emphasized(notice),
            emphasized(l10n::text(langs, "chat-card-highest-line", &[])),
        ],
        choices: choices(
            &l10n::text(langs, "chat-card-highest-confirm", &[]),
            &l10n::text(langs, "chat-choice-deny-install", &[]),
        ),
        scope: None,
        plugin_id: Some(plugin_id.to_owned()),
        secret_inputs: Vec::new(),
        settings: None,
        category: None,
        permissions,
        devices: Vec::new(),
    }
}

pub(crate) fn mark_nvme_risk(draft: &mut Draft, langs: &Languages) {
    let highest = permission_line(
        &crate::plugin::manifest::Permission::Capability {
            name: "SYS_ADMIN".to_owned(),
        },
        langs,
    );
    let mut found = false;
    for line in &mut draft.permissions {
        if line.permission == "devices.disk" {
            line.risk = highest.risk;
            line.notice.clone_from(&highest.notice);
            found = true;
        }
    }
    if !found {
        draft.permissions.push(highest);
    }
}
