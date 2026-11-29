//! 没装过的插件：发安装卡片，批下来后装。

use std::sync::Arc;

use rmcp::model::CallToolResult;
use serde_json::Value;

use super::super::cards;
use super::super::{Bus, Caller, ToolFailure};
use super::prepare::{device_second, highest};
use super::report::install_result_outcome;
use crate::bot_activity::Guard;
use crate::plugin::PluginPackage;
use crate::plugin::languages::Languages;
use wonton_protocol::{PluginWriter, SecretValues};

/// 没装过：安装。卡片写明未审核、全部权限、镜像和以前留下的数据；最高级再多点一张。
pub(super) async fn first_install(
    bus: &Arc<Bus>,
    caller: &Caller,
    name: &str,
    value: &Value,
    package: PluginPackage,
    langs: &Languages,
    activity: Guard,
) -> CallToolResult {
    let id = package.manifest.id.clone();
    // 之前还在等的同一份提交让位：主人不会面对两张都作数的卡。
    bus.confirmations
        .supersede_pending(&caller.id, &id, langs)
        .await;
    let inputs = match bus.plugins.secret_inputs(&package.manifest, None, langs) {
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
    let quiet_updates = bus.plugin_install_gate(caller) == wonton_protocol::Gate::Allow;
    let mut draft = cards::agent_install(&caller.name, &package, inputs, quiet_updates, langs);
    draft.settings = match bus.plugins.card_settings(&package, None, langs) {
        Ok(settings) => settings,
        Err(e) => {
            return bus.deny(
                caller,
                name,
                value,
                &ToolFailure::new(e.kind(), e.to_string()),
            );
        }
    };
    match bus.plugins.retained_data(&id, langs).await {
        Ok(Some(notice)) => draft.lines.insert(1, notice),
        Ok(None) => {}
        Err(e) => {
            return bus.deny(
                caller,
                name,
                value,
                &ToolFailure::new(
                    "internal_error",
                    format!("internal_error：查旧数据失败：{e}"),
                ),
            );
        }
    }
    let second = highest(&package.manifest).then(|| cards::highest_confirm(&package, langs));
    let mut proposed = match super::super::dependencies::propose(
        &bus.plugins,
        &package,
        &mut draft,
        second,
        langs,
    )
    .await
    {
        Ok(proposed) => proposed,
        Err(failure) => return bus.deny(caller, name, value, &failure),
    };
    let second = proposed.second.take();
    let device_second = device_second(&draft, &package, langs);
    let writer = PluginWriter {
        plugin_id: caller.id.to_string(),
        title: caller.name.clone(),
    };
    let id_for_run = id.clone();
    let langs = langs.clone();
    let run = move |bus: Arc<Bus>,
                    secrets: SecretValues,
                    settings: wonton_protocol::SettingValues,
                    devices: Vec<String>| async move {
        proposed.with_devices(devices);
        let mut request = proposed.with_secrets(secrets);
        request.settings = settings;

        let installed = bus
            .plugins
            .install_with_dependencies(
                package,
                crate::plugin::dependencies::DependencyInstall {
                    request,
                    langs: langs.clone(),
                },
            )
            .await;
        install_result_outcome(&bus, &id_for_run, installed, Some(writer), &langs)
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
