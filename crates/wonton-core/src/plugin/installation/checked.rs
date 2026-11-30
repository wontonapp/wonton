//! 安装的入口和提交边界：检查、占位、部署，失败按层回滚。

use super::super::capabilities::unsupported_model_dependency;
use super::super::grant::check_permissions;
use super::super::install_entry::check_runtime;
use super::super::install_failure::RetryInstall;
use super::super::install_hosted::is_containerless;
use super::super::lan::webui::switched;
use super::super::languages::Languages;
use super::super::lifecycle::{Grants, Undo};
use super::super::listed::Listed;
use super::super::manager::{Entry, InstallError, PluginManager, PluginView, now_secs};
use super::super::manifest::{ManifestExt, Permission};
use super::super::models::uses_models;
use super::super::package::PluginPackage;
use super::super::render::dry_run;
use super::super::store::{EnabledPermission, permission_set};
use super::InstallDecision;

impl PluginManager {
    /// 检查并部署，API 安装和预装（见 [`crate::plugin::preinstall`]）共用。
    // 装插件要的几样各管各的来源，打包反而看不清哪来的（同 deploy_retained）。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::plugin) async fn install_checked(
        &self,
        package: PluginPackage,
        granted: &[Permission],
        enabled: &[EnabledPermission],
        lan_webui: bool,
        devices: &[String],
        settings: std::collections::BTreeMap<String, serde_json::Value>,
        langs: &Languages,
    ) -> Result<PluginView, InstallError> {
        let id = package.manifest.id.clone();
        tracing::info!(plugin = %id, operation = "install", phase = "start", "插件安装开始");
        let result = self
            .install_checked_guarded(
                package, granted, enabled, lan_webui, devices, settings, langs,
            )
            .await;
        match &result {
            Ok(_) => tracing::info!(
                plugin = %id,
                operation = "install",
                phase = "finish",
                result = "succeeded",
                "插件安装完成"
            ),
            Err(error) => tracing::error!(
                plugin = %id,
                operation = "install",
                phase = "finish",
                result = "failed",
                error_kind = error.kind(),
                reason = %error,
                "插件安装失败"
            ),
        }
        result
    }

    // 装决策的完整输入（包、权限、网络、设备、设置、语言）一起进守卫，拆了反而要再造中间结构。
    #[allow(clippy::too_many_arguments)]
    async fn install_checked_guarded(
        &self,
        package: PluginPackage,
        granted: &[Permission],
        enabled: &[EnabledPermission],
        lan_webui: bool,
        devices: &[String],
        settings: std::collections::BTreeMap<String, serde_json::Value>,
        langs: &Languages,
    ) -> Result<PluginView, InstallError> {
        // 网关正在起就先等它就绪，再拿依赖锁：起网关的 start 也要这把锁，锁里等只能等到两分钟超时。
        // 没装（Absent）立即返回，下面的 provision 照旧用空变量装、靠以后的对账接上。
        if uses_models(&package.manifest)
            && let Err(error) = self.provider_when_ready(langs).await
        {
            tracing::info!(plugin = %package.manifest.id, error = %error, "模型网关没就绪，照样安装，变量留空等对账");
        }
        let _dependencies = self.dependencies.changing.lock().await;
        let before = self.snapshot_capability_state()?;
        let consumers = self
            .snapshot_install_consumers(&[&package.manifest], langs)
            .await?;
        let decision = InstallDecision {
            package,
            granted: granted.to_vec(),
            enabled: enabled.to_vec(),
            lan_webui,
            targets: None,
            devices: devices.to_vec(),
        };
        let manifest = decision.package.manifest.clone();
        // 保持 install 子树的 future 状态机在堆上：默认 2 MiB 测试线程栈装不下整条线性 await 链
        // （egress_plugin_failures… 的栈溢出）。
        match Box::pin(self.install_checked_retained(&decision, settings, None, langs)).await {
            Ok((view, undo)) => {
                if let Err(error) = self.capabilities_installed(&manifest, &[], false).await {
                    let mut failures = Vec::new();
                    if let Err(cleanup) = self.restore_capability_state(before, langs).await {
                        failures.push(cleanup.to_string());
                    }
                    // Keep the cold recovery future out of the normal install stack.
                    failures
                        .extend(Box::pin(self.restore_install_consumers(consumers, langs)).await);
                    let mut cause = self.failure_cause(&manifest.id, &error);
                    cause.cleanup_errors.extend(failures.iter().cloned());
                    failures.extend(
                        self.rollback_installed(&manifest.id, undo, &cause, None, langs)
                            .await,
                    );
                    return Err(self.install_rollback_error(error, failures, langs));
                }
                self.probe_fresh_consumer(&manifest).await;
                if manifest
                    .provides
                    .as_ref()
                    .is_some_and(|p| p.models.is_some())
                {
                    for (plugin, error) in self.reconcile_models_locked().await {
                        tracing::error!(%plugin, %error, "模型网关装好了，接上使用方失败");
                    }
                }
                Ok(view)
            }
            Err(error) => {
                let mut failures = Vec::new();
                if let Err(cleanup) = self.restore_capability_state(before, langs).await {
                    failures.push(cleanup.to_string());
                }
                self.append_install_cleanup(&manifest.id, &failures, langs);
                Err(self.install_rollback_error(error, failures, langs))
            }
        }
    }

    pub(in crate::plugin) async fn install_checked_retained(
        &self,
        decision: &InstallDecision,
        settings: std::collections::BTreeMap<String, serde_json::Value>,
        retry: Option<&RetryInstall>,
        langs: &Languages,
    ) -> Result<(PluginView, Undo), InstallError> {
        let InstallDecision {
            package,
            granted,
            enabled,
            lan_webui,
            targets,
            devices: chosen_devices,
        } = decision;
        let manifest = &package.manifest;
        check_runtime(manifest, langs)?;
        self.check_not_upgrading(langs)?;
        if !is_containerless(manifest) {
            dry_run(package, langs)?;
        }
        self.check_icon(package, langs).await?;
        check_permissions(manifest, granted, enabled, langs)?;
        unsupported_model_dependency(manifest, langs)?;
        if is_containerless(manifest) {
            return self.install_containerless(package, granted, langs).await;
        }
        self.check_hosted_provider(manifest, langs)?;
        self.check_requirements(manifest, langs).await?;
        self.check_egress(manifest, langs).await?;
        let effective = manifest.effective_permissions(&permission_set(enabled));
        let gpu = self.gpu_grant(manifest, &effective, langs).await?;
        let (devices, device_record) =
            self.resolve_devices(manifest, &effective, chosen_devices, true, langs)?;
        let lan_webui = *lan_webui && switched(package).is_some();
        let lan = self.lan_grant(package, lan_webui, langs).await?;
        self.reserve(
            &Listed::new(package, now_secs(), lan_webui, false, Default::default()),
            langs,
        )?;
        let prepared = match targets {
            Some(targets) => {
                self.prepare_confirmed_dependencies(manifest, targets, langs)
                    .await
            }
            None => self.prepare_dependencies(manifest, langs).await,
        };
        if let Err(error) = prepared {
            self.installation_failed(
                &manifest.id,
                &error,
                self.install_stage(&manifest.id),
                Vec::new(),
                retry
                    .filter(|retry| retry.package.manifest.id == manifest.id)
                    .cloned(),
                langs,
            );
            return Err(error);
        }
        match self
            .deploy_retained(
                package,
                granted,
                enabled,
                Grants {
                    gpu,
                    lan,
                    devices,
                    device_record,
                },
                settings,
                retry,
                langs,
            )
            .await
        {
            Ok((deployed, undo)) => {
                let listed = Listed::new(
                    package,
                    now_secs(),
                    lan_webui,
                    deployed.firewalled,
                    Default::default(),
                );
                let view = {
                    let mut plugins = self.plugins.write().expect("插件表锁中毒");
                    let entry = Entry::running(listed, deployed);
                    let view = self.view(&manifest.id, &entry);
                    plugins.insert(manifest.id.clone(), entry);
                    view
                };
                if let Err(error) = self.register_capability_provider(manifest) {
                    let cause = self.failure_cause(&manifest.id, &error);
                    let failures = self
                        .rollback_installed(&manifest.id, undo, &cause, retry, langs)
                        .await;
                    return Err(self.install_rollback_error(error, failures, langs));
                }
                self.changed();
                // 装好立即补共享密码并落盘；失败只留待完成，插件已经装好。
                self.reconcile_credentials(&manifest.id).await;
                Ok((view, undo))
            }
            Err(error) => Err(error),
        }
    }
}
