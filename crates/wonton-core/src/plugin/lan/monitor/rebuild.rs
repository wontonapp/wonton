//! 按安装记录重新渲染并重建：先拉好镜像再换容器，拉不到时旧容器照常跑。

use std::collections::BTreeSet;
use std::net::IpAddr;

use super::super::ADDRESSES_VAR;
use super::super::select::Plan;
use crate::plugin::health_gate::Gate;
use crate::plugin::languages::Languages;
use crate::plugin::manager::{Deployed, InstallError, PluginManager, PluginStatus};
use crate::plugin::manifest::PluginId;
use crate::plugin::package::PluginPackage;
use crate::plugin::render::render;
use crate::plugin::store::InstalledRecord;

impl PluginManager {
    /// 插件还在运行或异常（没在安装、卸载）时记为正在重建，返回记上了没有。和卸载一样在插件表的锁里判断。
    pub(in crate::plugin) fn begin_rebuild(&self, id: &PluginId) -> bool {
        let plugins = self.plugins.write().expect("插件表锁中毒");
        let idle = matches!(
            plugins.get(id).map(|e| &e.status),
            Some(PluginStatus::Running | PluginStatus::Stopped | PluginStatus::Degraded { .. })
        );
        idle && self.lan.begin(id)
    }

    /// `plan` 为空时地址没变，只核对插件（异常的插件恢复过来）。
    pub(super) async fn relocate(
        &self,
        id: &PluginId,
        plan: Option<&Plan>,
        langs: &Languages,
    ) -> Result<Deployed, InstallError> {
        let record = self
            .store
            .load(id)?
            .ok_or_else(|| InstallError::not_installed(langs, id))?;
        let mut package = PluginPackage::with_files(&record.source, record.files.clone(), langs)?;
        package.origin = record.origin.clone();
        if let Some(plan) = plan {
            self.rebuild_lan(&package, &record, plan).await?;
        }
        self.reconcile_running(&package, &record).await
    }

    /// 照安装时一样渲染，重建局域网端口、插值用到地址、以及共用它们网络命名空间的服务。
    pub(in crate::plugin::lan) async fn rebuild_lan(
        &self,
        package: &PluginPackage,
        record: &InstalledRecord,
        plan: &Plan,
    ) -> Result<(), InstallError> {
        // 要迁就先预留+按新网段渲染：渲染失败放掉预留，旧网络和旧容器一个不动，插件照原样跑。
        let (pending, reservation) = match self.prepare_migration(&package.manifest).await? {
            Some((pending, reservation)) => (Some(pending), Some(reservation)),
            None => (None, None),
        };
        let bind: Vec<IpAddr> = plan.bind.iter().map(|bound| bound.ip).collect();
        let grant = self.lan_grant_on(package, record.lan_webui, bind, plan.announce.clone());
        let mut ctx = self
            .rebuild_context(package, record, Some(grant), pending.as_ref())
            .await?;
        let langs = self.owner_languages();
        // Bot 的 Matrix 变量和总线地址也要填：Bot 服务的容器引用了它们，令牌从旧容器读回。
        self.fill_bot_vars(package, &mut ctx, &langs).await?;
        let mut render_plan = render(package, &ctx, &langs)?;
        match (&pending, reservation) {
            (Some(pending), Some(reservation)) => {
                self.apply_migration(
                    &package.manifest,
                    pending,
                    reservation,
                    ctx.egress.is_some(),
                    &langs,
                )
                .await?;
            }
            (None, None) => {
                let mut services: BTreeSet<String> = package
                    .manifest
                    .lan
                    .iter()
                    .flat_map(|lan| &lan.ports)
                    .map(|port| port.service.clone())
                    .collect();
                services.extend(
                    render_plan
                        .containers
                        .iter()
                        .filter(|c| c.variables.contains(ADDRESSES_VAR))
                        .map(|c| c.service.clone()),
                );
                render_plan.retain_services(&services);
            }
            _ => unreachable!("迁移标记和预留成对出现"),
        }
        // 局域网重建是主人正在等着的一次性操作，和安装、启动同一条规则。
        self.replace_containers(&ctx, render_plan, Gate::StartPeriod)
            .await
    }
}
