//! 托管能力的提供方与托管插件的状态：找提供方、看它有没有在提供、装第二个提供方时拦下。

use std::collections::BTreeMap;

use wonton_protocol::{CapabilityProviderRef, PluginHint, PluginHintCategory};

use super::super::capabilities::{self, STATIC_WEB};
use super::super::install_storage::required_hosted;
use super::super::languages::Languages;
use super::super::manager::{Entry, InstallError, PluginManager, PluginStatus};
use super::super::manifest::{Manifest, PluginId, Runtime};
use super::Provider;
use crate::l10n;

/// 不起容器的形态。
pub(in crate::plugin) fn is_containerless(manifest: &Manifest) -> bool {
    matches!(manifest.runtime, Runtime::StaticWeb | Runtime::Link)
}

/// 托管形态要的能力：`runtime` 的名字就是能力名（ADR-0080 第 2 节）。
pub(in crate::plugin) fn hosted_capability(manifest: &Manifest) -> Option<&'static str> {
    (manifest.runtime == Runtime::StaticWeb).then_some(STATIC_WEB.name)
}

/// 在插件表里找一项托管能力的提供方。同一能力只认一个：装第二个时 [`PluginManager::check_hosted_provider`] 拦下。
pub(in crate::plugin) fn provider_in(
    plugins: &BTreeMap<PluginId, Entry>,
    capability: &str,
    langs: &Languages,
) -> Option<Provider> {
    plugins.iter().find_map(|(id, entry)| {
        let listed = entry.listed.as_ref()?;
        let provides = listed.manifest.provides.as_ref()?;
        provides.capabilities.contains_key(capability).then(|| {
            let serving = entry.status == PluginStatus::Running
                || provides
                    .capabilities
                    .get(capability)
                    .is_some_and(|spec| entry.serving.contains(&spec.service))
                    && matches!(entry.status, PluginStatus::Degraded { .. });
            Provider {
                id: id.clone(),
                title: langs.pick_owned(&entry.title),
                endpoint: serving
                    .then(|| entry.hosted.get(capability).cloned())
                    .flatten(),
            }
        })
    })
}

/// 托管插件的状态由提供方决定：自己的记录是“运行中”时，提供方没在运行就如实标异常（ADR-0053 的“依赖的插件
/// 没有在运行”），不显示成插件自己坏了。
pub(in crate::plugin) fn effective_status(
    plugins: &BTreeMap<PluginId, Entry>,
    entry: &Entry,
    langs: &Languages,
) -> PluginStatus {
    let Some(listed) = entry.listed.as_ref() else {
        return entry.status.clone();
    };
    if entry.status != PluginStatus::Running {
        return entry.status.clone();
    }
    required_hosted(&listed.manifest)
        .into_iter()
        .find_map(|capability| not_serving(plugins, capability, langs))
        .unwrap_or(PluginStatus::Running)
}

/// 这项能力的提供方没在提供时的状态；在提供时为空。
fn not_serving(
    plugins: &BTreeMap<PluginId, Entry>,
    capability: &str,
    langs: &Languages,
) -> Option<PluginStatus> {
    Some(match provider_in(plugins, capability, langs) {
        Some(Provider {
            endpoint: Some(_), ..
        }) => return None,
        Some(provider) => PluginStatus::Degraded {
            reason: l10n::text(
                langs,
                "plugin-hosted-provider-not-running",
                &[("provider", provider.title.into())],
            ),
        },
        None => PluginStatus::Degraded {
            reason: l10n::text(
                langs,
                "plugin-hosted-provider-missing",
                &[("capability", capability.into())],
            ),
        },
    })
}

impl PluginManager {
    /// 托管能力的提供方，按插件表现在的样子。
    pub(crate) fn hosted_provider(&self, capability: &str) -> Option<Provider> {
        let langs = self.owner_languages();
        let plugins = self.plugins.read().expect("插件表锁中毒");
        provider_in(&plugins, capability, &langs)
    }

    /// 详情页的轻提示：托管插件的提供方没在运行（ADR-0053 的 `dependency_stopped`）。
    pub(in crate::plugin) fn hosted_hint(&self, manifest: &Manifest) -> Option<PluginHint> {
        let provider = required_hosted(manifest)
            .into_iter()
            .filter_map(|capability| self.hosted_provider(capability))
            .find(|provider| provider.endpoint.is_none())?;
        Some(PluginHint {
            category: PluginHintCategory::DependencyStopped,
            detail: None,
            provider: Some(CapabilityProviderRef {
                id: provider.id.to_string(),
                title: provider.title,
                high_privilege: false,
            }),
            capability: None,
        })
    }

    /// 一项托管能力只能有一个提供方：网关按能力名找它，两个时不知道转给谁。
    pub(in crate::plugin) fn check_hosted_provider(
        &self,
        manifest: &Manifest,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let Some(provides) = &manifest.provides else {
            return Ok(());
        };
        for name in provides.capabilities.keys() {
            if capabilities::lookup(name).is_none_or(|c| c.hosted.is_none()) {
                continue;
            }
            if let Some(other) = self.hosted_provider(name).filter(|p| p.id != manifest.id) {
                return Err(InstallError::Conflict(l10n::text(
                    langs,
                    "plugin-hosted-provider-taken",
                    &[
                        ("capability", name.as_str().into()),
                        ("other", other.title.into()),
                    ],
                )));
            }
        }
        Ok(())
    }

    /// 正在用这个插件提供的托管能力的插件：卸载提供方时照 ADR-0053 拦下。
    pub(in crate::plugin) fn hosted_users(&self, id: &PluginId) -> Vec<String> {
        let plugins = self.plugins.read().expect("插件表锁中毒");
        let Some(provides) = plugins
            .get(id)
            .and_then(|entry| entry.listed.as_ref())
            .and_then(|listed| listed.manifest.provides.clone())
        else {
            return Vec::new();
        };
        let langs = self.owner_languages();
        plugins
            .iter()
            .filter(|(other, _)| *other != id)
            .filter_map(|(_, entry)| {
                let listed = entry.listed.as_ref()?;
                required_hosted(&listed.manifest)
                    .into_iter()
                    .any(|capability| provides.capabilities.contains_key(capability))
                    .then(|| langs.pick_owned(&entry.title))
            })
            .collect()
    }
}
