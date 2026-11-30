//! 按依赖顺序启动常驻容器：跳过一次性服务和被设备挡住的服务，逐个等就绪，最后接回中继。

use crate::l10n;

use super::super::bot_services::bot_services;
use super::super::compose::DependCondition;
use super::super::health::{self, Target};
use super::super::health_gate::Wait;
use super::super::languages::Languages;
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::PluginId;
use super::super::names::LABEL_PLUGIN;
use super::super::package::PluginPackage;
use super::super::render::start_order;
use super::super::store::InstalledRecord;
use super::{StartSettled, container_gone_after_start_timeout};

impl PluginManager {
    pub(super) async fn start_resident_containers(
        &self,
        package: &PluginPackage,
        record: &InstalledRecord,
        wait: Wait,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let id = &package.manifest.id;
        let slug = id.slug();
        let dependencies = package.service_dependencies(langs)?;
        let order = start_order(
            dependencies
                .iter()
                .map(|(name, deps)| (*name, deps.iter().map(|(name, _)| name.clone()).collect()))
                .collect(),
            langs,
        )?;
        let one_shot = package.one_shot_services();
        let bot_services = bot_services(&package.manifest);
        let bots = self.bot_names(&package.manifest.id);
        let blocked = self
            .recovery_devices(&package.manifest, record)?
            .blocked_services(package, langs)?;
        // 要启动的容器：Bot 服务的按 Bot 一组，其余全插件一份；启动顺序不变。
        let name_of = |service: &str, bot: Option<&str>| match bot {
            Some(bot) => self.cfg.instance.bot_container(&slug, service, bot),
            None => self.cfg.instance.container(&slug, service),
        };
        let mut group: Vec<(&str, Option<&str>)> = Vec::new();
        for service in &order {
            if one_shot.contains(service.as_str()) || blocked.contains(service.as_str()) {
                continue;
            }
            if bot_services.contains(service.as_str()) && !bots.is_empty() {
                group.extend(
                    bots.iter()
                        .map(|bot| (service.as_str(), Some(bot.as_str()))),
                );
            } else {
                group.push((service.as_str(), None));
            }
        }
        self.check_ownership(id, &group, &name_of, langs).await?;
        self.register_source(&package.manifest, &self.cfg.instance.network(&slug))
            .await?;
        for (service, bot) in &group {
            // 一次性服务不重跑（见 `plugin::start` 的模块说明）：它上次以 0 退出才算满足。
            let deps: Vec<(String, DependCondition)> = dependencies[service]
                .iter()
                .map(|(dependency, condition)| {
                    let condition = if one_shot.contains(dependency.as_str()) {
                        DependCondition::ServiceCompletedSuccessfully
                    } else {
                        *condition
                    };
                    // 依赖的 Bot 服务是同一个 Bot 的那份；全插件一份的服务就它自己。
                    let dep_bot = bot.filter(|_| bot_services.contains(dependency.as_str()));
                    (name_of(dependency, dep_bot), condition)
                })
                .collect();
            self.wait_dependencies(
                Some(&package.manifest),
                &deps,
                &name_of(service, *bot),
                wait,
                langs,
            )
            .await?;
            let name = name_of(service, *bot);
            if let StartSettled::Missing = self.start_settled(&name).await? {
                return Err(container_gone_after_start_timeout(langs, &name));
            }
        }
        for (service, bot) in &group {
            let name = name_of(service, *bot);
            let webui_health = self.webui_health(&package.manifest, service).await?;
            health::wait_for(
                &self.engine,
                &self.http,
                &name,
                Target::Ready,
                webui_health.as_ref(),
                wait,
                langs,
            )
            .await?;
        }
        self.ensure_relays(&package.manifest, record).await?;
        Ok(())
    }

    /// 启动前逐个确认归属：同名但被别的容器占用时不碰它。
    async fn check_ownership(
        &self,
        id: &PluginId,
        group: &[(&str, Option<&str>)],
        name_of: &impl Fn(&str, Option<&str>) -> String,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        for (service, bot) in group {
            let name = name_of(service, *bot);
            let info = self.engine.inspect_container(&name).await?.ok_or_else(|| {
                InstallError::Unhealthy(l10n::text(
                    langs,
                    "plugin-install-container-missing",
                    &[("name", name.as_str().into())],
                ))
            })?;
            let labels = info
                .config
                .and_then(|config| config.labels)
                .unwrap_or_default();
            if !self.cfg.instance.owns(&labels)
                || labels.get(LABEL_PLUGIN).map(String::as_str) != Some(id.as_str())
            {
                return Err(InstallError::Conflict(l10n::text(
                    langs,
                    "plugin-install-container-not-owned",
                    &[
                        ("name", name.as_str().into()),
                        ("id", id.to_string().into()),
                    ],
                )));
            }
        }
        Ok(())
    }
}
