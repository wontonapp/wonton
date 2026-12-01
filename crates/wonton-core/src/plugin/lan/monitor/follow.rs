//! 让一个插件跟上检测结果：没有地址或核对失败时标为异常，地址变了才重建，恢复了就清掉异常。

use std::collections::BTreeSet;
use std::net::IpAddr;

use super::super::LanSpec;
use super::super::select::Plan;
use super::Detected;
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manager::{Deployed, Entry, PluginManager, PluginStatus};
use crate::plugin::manifest::PluginId;

impl PluginManager {
    /// 局域网入口跟上这次检测。放在检测锁外：卸载先拿入口的串行锁再拿检测锁，这里反过来拿会死锁。
    pub(in crate::plugin::lan) async fn follow_entry(
        &self,
        detected: &Detected,
        announce: Option<&[super::super::announce::Announced]>,
    ) {
        if let Some(gateway) = self.clients_gateway() {
            let picked = super::super::entry_address::pick(detected, announce);
            crate::clients::lan_forward::follow(&gateway, picked).await;
        }
    }

    /// 让一个插件跟上这次检测的结果。只碰在运行的和因为局域网异常的插件：安装、卸载中的不碰，别的原因异常的
    /// （比如卸载没做完）也不碰。
    pub(super) async fn follow_lan(
        &self,
        id: &PluginId,
        spec: &LanSpec,
        plan: &Result<Plan, String>,
        langs: &Languages,
    ) {
        if self.explicitly_stopped(id).unwrap_or(true) || self.recovery_pending(id) {
            return;
        }
        let running = self.status_of(id) == Some(PluginStatus::Running);
        if !running && !self.lan.is_degraded(id) {
            return;
        }
        // 端口全关了（关开关失败后还异常着）：不看地址，只核对。
        let plan = match plan {
            _ if spec.ports.is_empty() => None,
            Ok(plan) => Some(plan),
            Err(reason) => {
                return self.lan_failed(
                    id,
                    l10n::text(
                        langs,
                        "plugin-settings-lan-select-failed",
                        &[("reason", reason.as_str().into())],
                    ),
                );
            }
        };
        let moved = match plan {
            None => None,
            Some(plan) => match self.lan_published(id, spec).await {
                Ok(current) => {
                    let wanted: BTreeSet<IpAddr> = plan.bind.iter().map(|bound| bound.ip).collect();
                    (current.as_ref() != Some(&wanted)).then_some(plan)
                }
                Err(e) => {
                    return self.lan_failed(
                        id,
                        l10n::text(
                            langs,
                            "plugin-settings-lan-lookup-failed",
                            &[("error", e.to_string().into())],
                        ),
                    );
                }
            },
        };
        if moved.is_none() && running {
            return;
        }
        if !self.begin_rebuild(id) {
            return;
        }
        let result = self.relocate(id, moved, langs).await;
        self.lan.end(id);
        match result {
            Ok(deployed) => {
                tracing::info!(plugin = %id, rebuilt = moved.is_some(), "插件已跟上局域网地址");
                self.lan.clear_degraded(id);
                self.lan_restored(id, deployed);
            }
            Err(e) if moved.is_some() => self.lan_failed(
                id,
                l10n::text(
                    langs,
                    "plugin-settings-lan-rebuild-failed",
                    &[("error", e.to_string().into())],
                ),
            ),
            Err(e) => self.lan_failed(
                id,
                l10n::text(
                    langs,
                    "plugin-settings-lan-check-failed",
                    &[("error", e.to_string().into())],
                ),
            ),
        }
    }

    /// 标为异常，以后每次检测都重新处理它。只改在运行的和已经因为局域网异常的插件。
    pub(in crate::plugin::lan) fn lan_failed(&self, id: &PluginId, reason: String) {
        tracing::warn!(plugin = %id, %reason, "插件的局域网端口异常");
        let mut plugins = self.plugins.write().expect("插件表锁中毒");
        let Some(entry) = plugins.get_mut(id) else {
            return;
        };
        let ours = entry.status == PluginStatus::Running || self.lan.is_degraded(id);
        let Some(listed) = entry.listed.clone().filter(|_| ours) else {
            return;
        };
        *entry = Entry::new(listed, PluginStatus::Degraded { reason }, None);
        self.lan.mark_degraded(id);
        drop(plugins);
        self.changed();
    }

    fn lan_restored(&self, id: &PluginId, deployed: Deployed) {
        let mut plugins = self.plugins.write().expect("插件表锁中毒");
        if let Some(entry) = plugins.get_mut(id)
            && let Some(listed) = entry.listed.clone()
        {
            *entry = Entry::running(listed, deployed);
        }
        drop(plugins);
        self.changed();
    }
}
