//! 已装插件的更新：不打扰主人的直接升级，和其余情况下的更新卡片。

use std::collections::BTreeMap;
use std::sync::Arc;

use rmcp::model::CallToolResult;
use serde_json::{Value, json};

use super::super::agent_cards::upgrade_ran;
use super::super::audit::{Decision, Record};
use super::super::cards;
use super::super::{Bus, Caller, ToolFailure, with_failure};
use super::prepare::{highest, update_confirmations};
use super::report::{result, update_header};
use crate::bot_activity::Guard;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::Permission;
use crate::plugin::privileges::{self, CapabilityRisk};
use crate::plugin::store::InstalledRecord;
use crate::plugin::{PluginPackage, UpgradeSwitches, package_files};
use wonton_protocol::{CardLine, PluginWriter, SecretValues};

/// 不打扰主人的更新：直接升级，写审计（ADR-0033 的“更新，权限没变宽”）。只有写它的 Bot 能更新；
/// 权限没变宽、没有很高或最高级、主人没开“每次都问”时走这里，发卡片的部分在 [`update`]。
async fn quiet_update(
    bus: &Arc<Bus>,
    caller: &Caller,
    name: &str,
    value: &Value,
    package: PluginPackage,
    record: &InstalledRecord,
    granted: Vec<Permission>,
) -> CallToolResult {
    let id = package.manifest.id.clone();
    let version = package.manifest.version.clone();
    let langs = bus.plugins.owner_languages();
    // 和发卡的更新同一套：可选项按执行时读到的记录沿用（#767）。
    let run = bus
        .plugins
        .upgrade_upload(
            &id,
            package,
            granted,
            UpgradeSwitches::Kept,
            record.lan_webui,
            &[],
            &Default::default(),
            &langs,
        )
        .await;
    bus.audit.record(&Record {
        caller: caller.id.as_str(),
        tool: name,
        arguments: value,
        decision: Decision::Allowed,
        basis: None,
        outcome: if run.is_ok() {
            Some("ok")
        } else {
            Some("failed")
        },
        files: &[],
    });
    match run {
        Ok(()) => result(&json!({
            "updated": id.to_string(),
            "version": version,
            "note": "权限没变宽，没有打扰你，已写进审计",
        })),
        Err(e) => with_failure(
            &format!("更新 {} 失败（{}）：{}", id, e.kind(), e),
            e.kind(),
        ),
    }
}

async fn quiet_update_detached(
    bus: &Arc<Bus>,
    caller: &Caller,
    name: &str,
    value: &Value,
    package: PluginPackage,
    (record, granted, activity): (InstalledRecord, Vec<Permission>, Guard),
) -> CallToolResult {
    let (bus, caller, name, value) = (bus.clone(), caller.clone(), name.to_owned(), value.clone());
    tokio::spawn(async move {
        let result = quiet_update(&bus, &caller, &name, &value, package, &record, granted).await;
        drop(activity);
        result
    })
    .await
    .unwrap_or_else(|e| with_failure(&format!("更新流程意外中止：{e}"), "internal_error"))
}

/// 写审计；其余发卡片，最高级再多点一张。摘要和装着的相同报“没有变化”。
pub(super) async fn update(
    bus: &Arc<Bus>,
    caller: &Caller,
    name: &str,
    value: &Value,
    package: PluginPackage,
    (record, langs, activity): (InstalledRecord, &Languages, Guard),
) -> CallToolResult {
    let deny = |failure: ToolFailure| bus.deny(caller, name, value, &failure);
    let id = package.manifest.id.clone();
    let owns = record
        .written_by
        .as_ref()
        .is_some_and(|w| w.plugin_id == caller.id.to_string());
    // 主人自己上传的插件（没有来源，也不归哪个 Bot）归主人：Agent 想接手得主人点头，更新
    // 一定发卡片，批下来后归属记成这个 Bot（#817）。官方、社区装的、别的 Bot 写的和系统
    // 插件照旧拒绝。
    let adopt = !owns
        && record.written_by.is_none()
        && record.origin.is_none()
        && !bus.plugins.is_system(&id);
    if !owns && !adopt {
        return deny(ToolFailure::new(
            "invalid_input",
            format!("invalid_input：{id} 已经装了，不是你写的插件，不能从这里更新"),
        ));
    }
    let installed_digest = package_files::digest(record.source.as_bytes(), &record.files);
    if installed_digest == package.digest() && !adopt {
        return deny(ToolFailure::new(
            "invalid_input",
            "invalid_input：没有变化：装着的就是这份（摘要相同）",
        ));
    }
    let risky = highest(&package.manifest)
        || package
            .manifest
            .permissions
            .iter()
            .any(|p| privileges::risk(p) == Some(CapabilityRisk::VeryHigh));
    let widened = cards::added_lines(&record, &package, langs);
    // 授予的就是新清单里写的：减权限时旧授予不作数，没变宽时它是子集。
    let granted = package.manifest.permissions.clone();
    // 新增的必填密钥没填过：发给主人填，没填也能升，升完是“待配置”。
    let filled = bus.plugins.store().secrets().load(&id).ok().flatten();
    let needs_secrets = package.manifest.secrets.iter().any(|(name, spec)| {
        matches!(spec, crate::plugin::manifest::SecretSpec::Input(input) if input.required)
            && !filled
                .as_ref()
                .is_some_and(|secrets| secrets.contains_key(name))
    });
    if !adopt
        && widened.is_empty()
        && !risky
        && !record.ask_every_update
        && !needs_secrets
        && bus.plugin_install_gate(caller) == wonton_protocol::Gate::Allow
    {
        // 不打扰主人：直接更新，写审计（ADR-0033 的“更新，权限没变宽”）。之前还在等的
        // 同一份提交让位，不能让主人批一份已经被盖掉的。
        bus.confirmations
            .supersede_pending(&caller.id, &id, langs)
            .await;
        return quiet_update_detached(
            bus,
            caller,
            name,
            value,
            package,
            (record, granted, activity),
        )
        .await;
    }
    let lan_webui = record.lan_webui;
    card_update(
        bus,
        caller,
        name,
        value,
        package,
        (record, langs, activity),
        (adopt, risky, widened),
        granted,
        lan_webui,
        filled,
    )
    .await
}

/// 发卡片的更新：接手（#817）的抬头不同，批下来后把归属记成这个 Bot。
#[allow(clippy::too_many_arguments)] // 卡片和执行要用的几个值，打包反而看不清哪来的。
async fn card_update(
    bus: &Arc<Bus>,
    caller: &Caller,
    name: &str,
    value: &Value,
    package: PluginPackage,
    (record, langs, activity): (InstalledRecord, &Languages, Guard),
    (adopt, risky, widened): (bool, bool, Vec<CardLine>),
    granted: Vec<Permission>,
    lan_webui: bool,
    filled: Option<BTreeMap<String, Vec<u8>>>,
) -> CallToolResult {
    let id = package.manifest.id.clone();
    let version = package.manifest.version.clone();
    if adopt {
        // 冷却（#817）：主人回绝或没理之后不再刷卡，让 Bot 过会儿再来。
        if let Some(wait) = bus.adopt_cooldown(&caller.id, &id) {
            let minutes = wait.as_secs().div_ceil(60);
            return bus.deny(
                caller,
                name,
                value,
                &ToolFailure::new(
                    "invalid_input",
                    format!("invalid_input：接手刚被回绝，{minutes} 分钟内不会再问"),
                ),
            );
        }
        bus.note_adopt_attempt(&caller.id, &id);
    }
    // 发卡片前让位：同一份插件只留一张等确认的卡。
    bus.confirmations
        .supersede_pending(&caller.id, &id, langs)
        .await;
    let quiet_updates = bus.plugin_install_gate(caller) == wonton_protocol::Gate::Allow;
    let (header, lines) = update_header(
        adopt,
        &widened,
        risky,
        &caller.name,
        &package,
        langs,
        quiet_updates,
    );
    let inputs = match bus
        .plugins
        .secret_inputs(&package.manifest, filled.as_ref(), langs)
    {
        Ok(inputs) => inputs,
        Err(e) => {
            return bus.deny(
                caller,
                name,
                value,
                &ToolFailure::new(e.kind(), e.to_string()),
            );
        }
    };
    let mut draft = cards::agent_update(
        &caller.name,
        &package,
        &header,
        &lines,
        &record.version,
        inputs,
        langs,
    );
    let to = crate::plugin::UpgradeTo::Upload(Box::new(package.clone()));
    let preview = match bus.plugins.preview_upgrade(&id, to, None, langs).await {
        Ok(preview) => preview,
        Err(e) => {
            return bus.deny(
                caller,
                name,
                value,
                &ToolFailure::new(e.kind(), e.to_string()),
            );
        }
    };
    draft.settings = preview.settings;
    draft.permissions = preview.permissions;
    draft.devices = preview.devices.unwrap_or_default();
    let (second, device_second) = update_confirmations(&draft, &package, langs);
    let id_for_run = id;
    let writer = adopt.then(|| PluginWriter {
        plugin_id: caller.id.to_string(),
        title: caller.name.clone(),
    });
    let run = move |bus: Arc<Bus>,
                    secrets: SecretValues,
                    settings: wonton_protocol::SettingValues,
                    devices: Vec<String>| {
        upgrade_ran(
            bus, id_for_run, version, package, granted, lan_webui, secrets, settings, devices,
            writer,
        )
    };
    bus.confirmed_twice(
        caller,
        name,
        value.clone(),
        (draft, second, device_second, None, activity),
        run,
    )
    .await
}
