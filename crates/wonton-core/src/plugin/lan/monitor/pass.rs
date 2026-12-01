//! 一次检测的整个流程：检测、跟进局域网入口、接着关没关掉的端口，再让每个插件跟上结果。

use std::collections::BTreeSet;
use std::net::IpAddr;

use super::super::LanSpec;
use super::Detected;
use crate::plugin::languages::Languages;
use crate::plugin::manager::{InstallError, PluginManager};
use crate::plugin::manifest::PluginId;

impl PluginManager {
    /// 检测一次，按结果更新开了局域网端口的插件和局域网入口，结论变了才写日志。
    pub(in crate::plugin) async fn lan_pass(
        &self,
        langs: &Languages,
    ) -> Result<Detected, InstallError> {
        let detected = self.follow_detection(langs).await?;
        self.follow_entry(&detected, self.lan.announce.as_deref())
            .await;
        Ok(detected)
    }

    pub(in crate::plugin::lan) async fn follow_detection(
        &self,
        langs: &Languages,
    ) -> Result<Detected, InstallError> {
        let _pass = self.lan.pass.lock().await;
        let detected = self.detect_lan(langs).await?;
        if self.lan.changed(detected.summary(langs)) {
            match &detected.result {
                Ok(_) => tracing::info!(addresses = %detected.summary(langs), "局域网地址"),
                Err(_) => tracing::warn!(problem = %detected.summary(langs), "选不出局域网地址"),
            }
        }
        self.follow_egress(&detected).await;
        self.finish_closing().await;
        let plan = match &detected.result {
            Ok(plan) => Ok(plan.clone()),
            Err(problem) => Err(problem.message.clone()),
        };
        if let Ok(plan) = &plan {
            let announce: BTreeSet<IpAddr> = plan.announce.iter().copied().collect();
            self.lan.addresses.send_if_modified(|current| {
                let changed = *current != announce;
                current.clone_from(&announce);
                changed
            });
        }
        for (id, spec) in self.lan_plugins() {
            self.follow_lan(&id, &spec, &plan, langs).await;
        }
        Ok(detected)
    }

    /// 关开关失败、端口还发布着的插件接着关。已经关了的不再重建，网页不用每次检测都断一下；恢复交给 [`Self::follow_lan`]。
    async fn finish_closing(&self) {
        let closing: Vec<(PluginId, LanSpec)> = {
            let plugins = self.plugins.read().expect("插件表锁中毒");
            plugins
                .iter()
                .filter(|(id, _)| self.lan.is_degraded(id))
                .filter_map(|(id, entry)| {
                    let listed = entry.listed.as_ref().filter(|l| !l.lan_webui)?;
                    let ports = listed.lan_switched.as_ref()?.ports.clone();
                    Some((
                        id.clone(),
                        LanSpec {
                            ports,
                            client: None,
                        },
                    ))
                })
                .collect()
        };
        for (id, spec) in closing {
            let closed = matches!(
                self.lan_published(&id, &spec).await,
                Ok(Some(addresses)) if addresses.is_empty()
            );
            let langs = self.owner_languages();
            if !closed && let Err(e) = self.change_lan_webui(&id, false, &langs).await {
                tracing::warn!(plugin = %id, error = %e, "接着关网页的局域网端口失败");
            }
        }
    }

    /// 开着局域网端口的插件和开着的端口。因为局域网异常的插件端口全关了也在内：要靠检测恢复。
    pub(in crate::plugin) fn lan_plugins(&self) -> Vec<(PluginId, LanSpec)> {
        let plugins = self.plugins.read().expect("插件表锁中毒");
        plugins
            .iter()
            .filter_map(|(id, entry)| {
                let listed = entry.listed.as_ref()?;
                let ports = listed.open_ports(listed.lan_webui);
                (!ports.is_empty() || self.lan.is_degraded(id)).then(|| {
                    (
                        id.clone(),
                        LanSpec {
                            ports,
                            client: None,
                        },
                    )
                })
            })
            .collect()
    }
}
