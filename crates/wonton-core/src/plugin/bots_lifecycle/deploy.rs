//! 起一个新 Bot 的容器、只换一个 Bot 的容器、按标签找它的容器。

use super::super::bot_services::BotVars;
use super::super::health_gate;
use super::super::lifecycle::Undo;
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::PluginId;
use super::super::names::LABEL_PLUGIN;
use super::super::package::PluginPackage;
use super::super::render::{LABEL_BOT, render};
use super::super::store::InstalledRecord;
use wonton_protocol::InstallStage;

impl PluginManager {
    /// 部署一个新 Bot 的容器：渲染时只放这一个 Bot 的变量，启动它的服务。
    pub(in crate::plugin) async fn start_bot_containers(
        &self,
        package: &PluginPackage,
        record: &InstalledRecord,
        bot: &str,
        mut runtime: BotVars,
    ) -> Result<(), InstallError> {
        let langs = self.owner_languages();
        self.prepare_bot_dependencies(&package.manifest, bot, &langs, None)
            .await?;
        runtime.dependencies = self.dependency_vars(&package.manifest, Some(bot))?;
        let lan = self.lan_grant(package, record.lan_webui, &langs).await?;
        let mut ctx = self.rebuild_context(package, record, lan, None).await?;
        ctx.bots.clear();
        ctx.bots.insert(bot.to_owned(), runtime);
        self.fill_bot_web_vars(&package.manifest, &mut ctx)?;
        self.sync_bot_web_clients(&package.manifest, &ctx).await?;
        let mut plan = render(package, &ctx, &langs)?;
        plan.containers.retain(|c| c.bot.as_deref() == Some(bot));
        let mut undo = Undo::default();
        let started = async {
            self.stage(&package.manifest.id, InstallStage::Preparing);
            self.prepare_images(&mut plan, Some(&package.manifest.id), &langs)
                .await?;
            self.stage(&package.manifest.id, InstallStage::Preparing);
            self.prepare_dirs(&ctx, &plan.dirs, &mut undo, &langs)?;
            // 镜像自带的 healthcheck 也算进时限：和 replace_bot_containers 一样先并入计划。
            self.rewrite_image_healthchecks(&ctx, &mut plan).await?;
            let wait = health_gate::deadline(&plan, ctx.install_limit, tokio::time::Instant::now());
            self.stage(&package.manifest.id, InstallStage::Starting);
            Box::pin(self.start_containers(
                Some(&package.manifest),
                &plan,
                Some(&package.manifest.id),
                &mut undo,
                wait,
                &langs,
            ))
            .await?;
            self.wait_bot_web(&package.manifest, bot, wait).await
        }
        .await;
        if let Err(e) = started {
            let failures = self.rollback(undo, &langs).await;
            let error = if failures.is_empty() {
                e
            } else {
                e.with_note(
                    &langs,
                    &format!("回滚未完成，可能有残留：{}", failures.join("；")),
                )
            };
            return Err(error);
        }
        self.refresh_bot_web_routes(&package.manifest).await?;
        Ok(())
    }

    /// 只重建一个 Bot 的容器：删掉它的，按计划换新的（镜像先拉好，拉不到时旧容器还在跑）。
    pub(in crate::plugin) async fn replace_bot_containers(
        &self,
        package: &PluginPackage,
        record: &InstalledRecord,
        bot: &str,
        mut runtime: BotVars,
    ) -> Result<(), InstallError> {
        let langs = self.owner_languages();
        self.prepare_bot_dependencies(&package.manifest, bot, &langs, None)
            .await?;
        runtime.dependencies = self.dependency_vars(&package.manifest, Some(bot))?;
        let lan = self.lan_grant(package, record.lan_webui, &langs).await?;
        let mut ctx = self.rebuild_context(package, record, lan, None).await?;
        ctx.bots.clear();
        ctx.bots.insert(bot.to_owned(), runtime);
        self.fill_bot_web_vars(&package.manifest, &mut ctx)?;
        let mut plan = render(package, &ctx, &langs)?;
        plan.containers.retain(|c| c.bot.as_deref() == Some(bot));
        let id = &package.manifest.id;
        let old = self.bot_containers(id, bot).await?;
        self.stage(id, InstallStage::Preparing);
        self.prepare_images(&mut plan, Some(id), &langs).await?;
        self.stage(id, InstallStage::Preparing);
        self.prepare_dirs(&ctx, &plan.dirs, &mut Undo::default(), &langs)?;
        for name in &old {
            self.engine.remove_container(name).await?;
        }
        self.rewrite_image_healthchecks(&ctx, &mut plan).await?;
        let wait = health_gate::deadline(&plan, ctx.install_limit, tokio::time::Instant::now());
        self.stage(id, InstallStage::Starting);
        Box::pin(self.start_containers(
            Some(&package.manifest),
            &plan,
            Some(id),
            &mut Undo::default(),
            wait,
            &langs,
        ))
        .await?;
        self.refresh_bot_web_routes(&package.manifest).await?;
        Ok(())
    }

    /// 这个 Bot 的容器名：按标签找（`wonton.bot`），实例不是这套核心的不算。
    pub(in crate::plugin) async fn bot_containers(
        &self,
        plugin: &PluginId,
        bot: &str,
    ) -> Result<Vec<String>, InstallError> {
        let instance = &self.cfg.instance;
        let found = self
            .engine
            .labeled(LABEL_PLUGIN, plugin.as_str(), |labels| {
                instance.owns(labels) && labels.get(LABEL_BOT).map(String::as_str) == Some(bot)
            })
            .await?;
        Ok(found.containers)
    }
}
