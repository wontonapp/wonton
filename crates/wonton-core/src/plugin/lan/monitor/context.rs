//! 重建容器用的上下文和替换动作，安装、升级、改设置也用同一套。

use super::super::LanGrant;
use crate::plugin::health_gate::Gate;
use crate::plugin::manager::{InstallError, PluginManager};
use crate::plugin::network_migration::PendingMigration;
use crate::plugin::package::PluginPackage;
use crate::plugin::render::{Deployment, InstallContext};
use crate::plugin::secrets;
use crate::plugin::store::InstalledRecord;

impl PluginManager {
    /// 重建已装插件的容器时的上下文：和安装时一样，凭据用存下的。Bot 的 Matrix 变量另外填（见 [`crate::plugin::egress`]）。
    pub(in crate::plugin) async fn rebuild_context(
        &self,
        package: &PluginPackage,
        record: &InstalledRecord,
        lan: Option<LanGrant>,
        migration: Option<&PendingMigration>,
    ) -> Result<InstallContext, InstallError> {
        let manifest = &package.manifest;
        let secrets = self.check_secrets(manifest).await?;
        let langs = self.owner_languages();
        let generated =
            secrets::generated_values(manifest, &secrets, &langs).map_err(InstallError::Storage)?;
        let secret = record.oidc_client_secret.as_deref();
        let mut ctx = self
            .install_context(
                manifest,
                secret,
                generated,
                &record.effective_permissions(manifest),
                &langs,
            )
            .await?;
        ctx.limits = record.limits;
        ctx.settings = record.settings.clone();
        ctx.devices = Some(self.recovery_devices(manifest, record)?);
        ctx.gpu = self
            .gpu_grant_recorded(
                manifest,
                &record.effective_permissions(manifest),
                record.gpu_vendor,
                &langs,
            )
            .await?;
        ctx.models = self.stored_model_vars(package)?;
        if let Some(network) = lan.as_ref().and_then(|grant| grant.network.as_ref())
            && self.engine.network_reach(network).await?.is_none()
        {
            let labels = self.cfg.instance.labels(&manifest.id);
            match migration.and_then(|m| m.lan) {
                Some(subnet) => {
                    self.engine
                        .create_lan_network_at(network, &labels, subnet)
                        .await?
                }
                None => self.engine.create_lan_network(network, &labels).await?,
            }
        }
        ctx.lan = lan;
        let network = self.cfg.instance.network(&ctx.slug);
        match migration.and_then(|m| m.main) {
            // 主网络要迁：变量按预留的新网段算（渲染成功才动旧网络）。
            Some(_) => {
                ctx.extra_hosts = migration.unwrap().extra_hosts.clone();
                ctx.core_address = migration.unwrap().core_address.clone();
                if let Some(egress) = ctx.egress.as_mut() {
                    egress.host_proxy = migration.unwrap().egress_host_proxy.clone();
                }
            }
            None => {
                ctx.extra_hosts = self.hosts_via_gateway(manifest, &network).await?;
                ctx.core_address = self.core_address_var(manifest, &network).await?;
                if let Some(egress) = ctx.egress.as_mut() {
                    egress.host_proxy = self.egress_host_proxy(&network).await?;
                }
            }
        }
        Ok(ctx)
    }

    /// 先把镜像拉好，再换掉计划里的容器：拉不到时旧容器还在跑。等健康的时限按 `gate` 取。
    pub(in crate::plugin) async fn replace_containers(
        &self,
        ctx: &InstallContext,
        plan: Deployment,
        gate: Gate,
    ) -> Result<(), InstallError> {
        self.replace_recorded(ctx, plan, gate).await
    }
}
