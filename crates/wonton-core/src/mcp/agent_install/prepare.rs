//! 装之前的准备：解析来源（`id` 查官方索引，`dir` 读 outbox 并校验），并备好要多点的卡片。

use std::os::fd::AsFd;
use std::sync::Arc;

use rmcp::model::CallToolResult;
use serde_json::Value;

use super::super::audience::Subject;
use super::super::cards;
use super::super::{Bus, Caller, ToolFailure};
use super::report::install_result_outcome;
use crate::bot_activity::Guard;
use crate::files::share_fs::saving;
use crate::plugin::PluginPackage;
use crate::plugin::check;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::Manifest;
use crate::plugin::privileges::{self, CapabilityRisk};
use wonton_protocol::SecretValues;

/// 清单里有最高级权限时，安装和更新都要多一张“我知道”的卡片（ADR-0036）。
pub(super) fn highest(manifest: &Manifest) -> bool {
    manifest
        .permissions
        .iter()
        .any(|p| privileges::risk(p) == Some(CapabilityRisk::Highest))
}

pub(super) fn device_second(
    draft: &cards::Draft,
    package: &PluginPackage,
    langs: &Languages,
) -> Option<cards::Draft> {
    draft
        .devices
        .iter()
        .any(|device| {
            device.kind == wonton_protocol::PluginDeviceKind::Disk
                && device.target.starts_with("/dev/nvme")
        })
        .then(|| cards::highest_confirm(package, langs))
}

pub(super) fn update_confirmations(
    draft: &cards::Draft,
    package: &PluginPackage,
    langs: &Languages,
) -> (Option<cards::Draft>, Option<cards::Draft>) {
    (
        highest(&package.manifest).then(|| cards::highest_confirm(package, langs)),
        device_second(draft, package, langs),
    )
}

/// `id` 路径：官方索引里的插件，和以前一样经确认卡片安装。
pub(super) async fn official(
    bus: &Arc<Bus>,
    caller: &Caller,
    name: &str,
    value: &Value,
    id: &str,
    activity: Guard,
) -> CallToolResult {
    let package = match super::super::core_tools::installable(bus, id).await {
        Ok(package) => package,
        Err(failure) => return bus.deny(caller, name, value, &failure),
    };
    let langs = bus.card_languages(caller, Subject::PluginAdmin);
    let inputs = match bus.plugins.secret_inputs(&package.manifest, None, &langs) {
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
    let mut draft = cards::install(&caller.name, &package.manifest, inputs, &langs);
    draft.settings = match bus.plugins.card_settings(&package, None, &langs) {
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
    match bus
        .plugins
        .retained_data(&package.manifest.id, &langs)
        .await
    {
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
    let second = highest(&package.manifest).then(|| cards::highest_confirm(&package, &langs));
    let mut proposed = match super::super::dependencies::propose(
        &bus.plugins,
        &package,
        &mut draft,
        second,
        &langs,
    )
    .await
    {
        Ok(proposed) => proposed,
        Err(failure) => return bus.deny(caller, name, value, &failure),
    };
    let second = proposed.second.take();
    let device_second = device_second(&draft, &package, &langs);
    let langs = langs.clone();
    let id_for_run = package.manifest.id.clone();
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
        install_result_outcome(&bus, &id_for_run, installed, None, &langs)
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

/// `dir` 路径：outbox 里的插件目录，校验、判定（安装还是更新、归谁写），然后卡片或直接更新。
pub(super) async fn from_dir(
    bus: &Arc<Bus>,
    caller: &Caller,
    name: &str,
    value: &Value,
    dir: &str,
    activity: Guard,
) -> CallToolResult {
    let deny = |failure: ToolFailure| bus.deny(caller, name, value, &failure);
    let app_data = bus.plugins.app_data_dir(&caller.id);
    // 目录 fd 一路钉住：校验和装的都是这一眼看到的包，中途换成软链接也出不去。
    let opened = match saving::outbox_dir(&app_data, dir) {
        Ok((opened, _)) => opened,
        Err(failure) => return deny(ToolFailure::new(failure.kind.as_str(), failure.to_string())),
    };
    let langs = bus.card_languages(caller, Subject::PluginAdmin);
    // 只读一次：对这个包做检查，装的就是校验的这一份，中间改文件换不掉。
    let package = match PluginPackage::load_dir_at(opened.as_fd(), &langs) {
        Ok(package) => package,
        Err(e) => {
            return deny(ToolFailure::new(
                "invalid_input",
                format!("invalid_input：插件包不合法：{e}"),
            ));
        }
    };
    // 和 wonton__check_plugin 同一份校验：有 problems 就不发卡片，全部列出来。
    let problems =
        match check::check_package(&package, opened.as_fd(), false, bus.plugins.images()).await {
            Ok(report) => report.problems,
            Err(e) => vec![e],
        };
    if !problems.is_empty() {
        return deny(ToolFailure::new(
            "invalid_input",
            format!("invalid_input：校验没过，改完再装：{}", problems.join("；")),
        ));
    }
    // 和 id 路径一样，卡片之前就知道这台主机装不装得了。
    if let Err(e) = bus.plugins.fits_host(&package.manifest, &langs).await {
        return deny(ToolFailure::new(
            "invalid_input",
            format!("invalid_input：{e}"),
        ));
    }
    let id = package.manifest.id.clone();
    let record = match bus.plugins.installed_record(&id) {
        Ok(record) => record,
        Err(e) => {
            return deny(ToolFailure::new(
                "internal_error",
                format!("internal_error：读插件记录失败：{e}"),
            ));
        }
    };
    match record {
        None => {
            super::install::first_install(bus, caller, name, value, package, &langs, activity).await
        }
        Some(record) => {
            super::update::update(
                bus,
                caller,
                name,
                value,
                package,
                (record, &langs, activity),
            )
            .await
        }
    }
}
