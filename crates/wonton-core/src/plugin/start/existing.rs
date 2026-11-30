//! 启动已有的安装：读记录、核对容器状态，缺容器/网络就按安装规格补齐，再交给常驻容器启动。

use std::collections::BTreeSet;

use tokio::time::Instant;
use wonton_protocol::PluginRecoveryStage;

use crate::l10n;

use super::super::bot_services::bot_services;
use super::super::health;
use super::super::health_gate::{Gate, Wait, deadline_from_configs};
use super::super::install_hosted::is_containerless;
use super::super::languages::Languages;
use super::super::manager::{Health, InstallError, PluginManager, PluginStatus, unreadable_record};
use super::super::manifest::{Manifest, PluginId};
use super::super::package::PluginPackage;
use super::super::reconcile::ContainersState;
use super::journal::Started;

impl PluginManager {
    pub(super) async fn start_existing(
        &self,
        id: &PluginId,
        before: &PluginStatus,
        langs: &Languages,
        gate: Gate,
        replacement: bool,
    ) -> Result<Started, InstallError> {
        let record = self
            .store
            .load(id)
            .map_err(|error| InstallError::RecordUnusable(unreadable_record(&error, langs)))?
            .ok_or_else(|| InstallError::not_installed(langs, id))?;
        let mut package = PluginPackage::with_files(&record.source, record.files.clone(), langs)?;
        package.origin = record.origin.clone();
        let devices = self.recovery_devices(&package.manifest, &record)?;
        self.start_dependency_providers(&package.manifest, langs, gate == Gate::StartPeriod)
            .await?;
        if is_containerless(&package.manifest) {
            let entry = self.restore_containerless(&package, &record, langs);
            if let PluginStatus::Degraded { reason } = &entry.status {
                return Err(InstallError::Unhealthy(reason.clone()));
            }
            return Ok(Started {
                health: entry.health.unwrap_or(Health::Unknown),
                serving: BTreeSet::new(),
                deployed: None,
            });
        }
        let checked = self.check_containers(&package, langs).await?;
        // 有容器不在：先照安装的路径重建再启动（见 `plugin::start` 的模块说明），不看别的核对结果——重建会把它们一起修好。
        let state = if replacement || checked.has_missing() || !devices.unavailable.is_empty() {
            ContainersState::Stopped
        } else {
            checked.ready(langs)?
        };
        if let ContainersState::Running(health) = &state
            && *before == PluginStatus::Running
        {
            return Ok(Started {
                health: *health,
                serving: checked.serving().clone(),
                deployed: None,
            });
        }
        // 没有渲染计划：等待时限从生效的 healthcheck（在容器配置里）算，和安装、升级同一条规则。
        let wait = match gate {
            Gate::StartPeriod => self.wait_deadline(&package).await?,
            Gate::InstallTimeout => {
                let now = Instant::now();
                Wait {
                    at: now + self.cfg.install_timeout,
                    budget: self.cfg.install_timeout,
                    started: now,
                }
            }
        };
        if let ContainersState::Stopped = state {
            self.set(id, PluginStatus::Installing, None);
            self.forget_bot_sync(id);
            // 网络被删了（开发栈 down、Docker 数据丢了）就先按安装的规格重建，核对才能把核心接回去。
            self.ensure_network(&package.manifest).await?;
            // 复用恢复核对，先把核心接回网络；依赖核心内部别名的服务才能启动。
            self.reconcile(&package, &record, gate).await?;
            // 渲染变了就重建，免得主人启动的还是旧配置的容器。
            let replaced = if replacement {
                self.recreate_interrupted(&package, &record, langs, gate)
                    .await?;
                true
            } else {
                self.recreate_on_drift(&package, &record, langs, true, gate, false)
                    .await?
            };
            if !replaced {
                self.recovery_stage(id, PluginRecoveryStage::Starting)?;
                self.start_resident_containers(&package, &record, wait, langs)
                    .await?;
            }
        } else if self.recovery_pending(id) {
            self.recreate_on_drift(&package, &record, langs, true, gate, false)
                .await?;
        }
        self.recovery_stage(id, PluginRecoveryStage::Reconciling)?;
        let deployed = self
            .reconcile(&package, &record, gate)
            .await?
            .ok_or_else(|| {
                InstallError::Unhealthy(l10n::text(langs, "plugin-install-resident-stopped", &[]))
            })?;
        if let (Some(upstream), Some(webui)) = (&deployed.upstream, &package.manifest.webui)
            && deployed.serving.contains(&webui.service)
        {
            let container = self.webui_container(&package.manifest, &webui.service);
            health::wait_webui(&self.http, upstream, &webui.path, &container, wait, langs).await?;
        }
        Ok(Started {
            health: deployed.health,
            serving: BTreeSet::new(),
            deployed: Some(deployed),
        })
    }

    /// 启动前把网络补齐（见 [`reconcile`] 的 `recreate_missing_network`）。
    async fn ensure_network(&self, manifest: &Manifest) -> Result<(), InstallError> {
        self.recreate_missing_network(manifest).await.map(|_| ())
    }

    /// 启动不重渲染计划：生效的 healthcheck（安装时把镜像自带的并了进去）在容器配置里，等待时限据此算。
    async fn wait_deadline(&self, package: &PluginPackage) -> Result<Wait, InstallError> {
        let slug = package.manifest.id.slug();
        let bot_services = bot_services(&package.manifest);
        let bots = self.bot_names(&package.manifest.id);
        let mut configs = Vec::new();
        for service in package.service_names() {
            let instances: Vec<String> = if bot_services.contains(service) && !bots.is_empty() {
                bots.iter()
                    .map(|bot| self.cfg.instance.bot_container(&slug, service, bot))
                    .collect()
            } else {
                vec![self.cfg.instance.container(&slug, service)]
            };
            for name in instances {
                let config = self
                    .engine
                    .inspect_container(&name)
                    .await?
                    .and_then(|info| info.config);
                configs.push(config.and_then(|config| config.healthcheck));
            }
        }
        Ok(deadline_from_configs(
            configs.iter().map(Option::as_ref),
            self.install_limit(&package.manifest),
            Instant::now(),
        ))
    }
}
