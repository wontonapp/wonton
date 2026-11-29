use std::collections::BTreeMap;

use super::super::{
    InstallError, Languages, Manifest, PluginId, PluginManager, PluginStatus, State,
};

impl PluginManager {
    pub(super) async fn rebuild_changed_capability_scopes(
        &self,
        manifest: &Manifest,
        before: &State,
        vars_before: BTreeMap<String, String>,
        bot_vars_before: BTreeMap<String, BTreeMap<String, String>>,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let pending = self.dependencies.load()?;
        if vars_before != self.dependency_vars(manifest, None)?
            || pending.connections.iter().any(|c| {
                c.consumer == manifest.id.as_str() && c.consumer_bot.is_none() && c.rebuild
            })
        {
            return self
                .rebuild_connected_consumer(manifest, before, langs)
                .await;
        }
        let mut failure: Option<InstallError> = None;
        for (bot, vars) in bot_vars_before {
            if (vars != self.dependency_vars(manifest, Some(&bot))?
                || pending.connections.iter().any(|c| {
                    c.consumer == manifest.id.as_str()
                        && c.consumer_bot.as_deref() == Some(bot.as_str())
                        && c.rebuild
                }))
                && let Err(error) = self.rebuild_capability_bot(&manifest.id, &bot, langs).await
            {
                failure = Some(match failure {
                    Some(previous) => error.with_note(langs, &previous.to_string()),
                    None => error,
                });
            }
        }
        failure.map_or(Ok(()), Err)
    }

    async fn rebuild_connected_consumer(
        &self,
        manifest: &Manifest,
        before: &State,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        if let Some(recovery) = self.lifecycle_status(&manifest.id)?.recovery {
            return Err(InstallError::UpstreamUnavailable(recovery.reason));
        }
        self.dependencies.change(|state| {
            for c in state
                .connections
                .iter_mut()
                .filter(|c| c.consumer == manifest.id.as_str())
            {
                c.rebuild = true;
            }
        })?;
        let result = self.rebuild_capability_consumer(&manifest.id, langs).await;
        self.dependencies.change(|state| {
            for c in state
                .connections
                .iter_mut()
                .filter(|c| c.consumer == manifest.id.as_str())
            {
                match &result {
                    Ok(()) => c.rebuild = false,
                    Err(error) => {
                        c.ready = before
                            .connections
                            .iter()
                            .any(|previous| previous.same_pair(c) && previous.ready);
                        c.problem = Some(error.to_string());
                    }
                }
            }
        })?;
        result
    }

    pub(in crate::plugin) async fn rebuild_capability_consumer(
        &self,
        id: &PluginId,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        if !self.begin_rebuild(id) {
            return Err(InstallError::Conflict(crate::l10n::text(
                langs,
                "plugin-install-conflict-rebuilding",
                &[("id", id.to_string().into())],
            )));
        }
        let result = self.rebuild_capability_consumer_inner(id, langs).await;
        self.lan.end(id);
        result
    }

    pub(in crate::plugin) async fn rebuild_capability_bot(
        &self,
        id: &PluginId,
        bot: &str,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let record = self
            .store
            .load(id)?
            .ok_or_else(|| InstallError::not_installed(langs, id))?;
        if record.lifecycle.desired == wonton_protocol::PluginDesiredState::Stopped {
            return Ok(());
        }
        if let Some(recovery) = self.lifecycle_status(id)?.recovery {
            return Err(InstallError::UpstreamUnavailable(recovery.reason));
        }
        let before = self.dependencies.load()?;
        let pending = before.connections.iter().any(|c| {
            c.consumer == id.as_str() && c.consumer_bot.as_deref() == Some(bot) && c.rebuild
        });
        if !pending
            && !matches!(
                self.status_of(id),
                Some(PluginStatus::Running | PluginStatus::Degraded { .. })
            )
        {
            return Ok(());
        }
        let package = super::super::super::upgrade::installed_package(&record, langs)?;
        self.dependencies.change(|state| {
            for c in state
                .connections
                .iter_mut()
                .filter(|c| c.consumer == id.as_str() && c.consumer_bot.as_deref() == Some(bot))
            {
                c.rebuild = true;
            }
        })?;
        let result = if package.manifest.bots.is_none() {
            self.rebuild_capability_consumer(id, langs).await
        } else if self.begin_rebuild(id) {
            let result = self.rebuild_bot(id, bot).await;
            self.lan.end(id);
            result
        } else {
            Err(InstallError::Conflict(crate::l10n::text(
                langs,
                "plugin-install-conflict-rebuilding",
                &[("id", id.to_string().into())],
            )))
        };
        self.dependencies.change(|state| {
            for c in state
                .connections
                .iter_mut()
                .filter(|c| c.consumer == id.as_str() && c.consumer_bot.as_deref() == Some(bot))
            {
                match &result {
                    Ok(()) => c.rebuild = false,
                    Err(error) => {
                        c.ready = before
                            .connections
                            .iter()
                            .any(|previous| previous.same_pair(c) && previous.ready);
                        c.problem = Some(error.to_string());
                    }
                }
            }
        })?;
        self.changed();
        result
    }

    async fn rebuild_capability_consumer_inner(
        &self,
        id: &PluginId,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let pending_rebuild = self
            .dependencies
            .load()?
            .connections
            .iter()
            .any(|c| c.consumer == id.as_str() && c.rebuild);
        if !pending_rebuild
            && !matches!(
                self.status_of(id),
                Some(PluginStatus::Running | PluginStatus::Degraded { .. })
            )
        {
            return Ok(());
        }
        let record = self
            .store
            .load(id)?
            .ok_or_else(|| InstallError::not_installed(langs, id))?;
        if record.lifecycle.desired == wonton_protocol::PluginDesiredState::Stopped {
            return Ok(());
        }
        let package = super::super::super::upgrade::installed_package(&record, langs)?;
        let lan = self.lan_grant(&package, record.lan_webui, langs).await?;
        let mut ctx = self.rebuild_context(&package, &record, lan, None).await?;
        self.fill_bot_vars(&package, &mut ctx, langs).await?;
        let plan = super::super::super::render::render(&package, &ctx, langs)?;
        let deployed = async {
            self.replace_containers(
                &ctx,
                plan,
                super::super::super::health_gate::Gate::StartPeriod,
            )
            .await?;
            self.reconcile_running(&package, &record).await
        }
        .await;
        let mut plugins = self.plugins.write().expect("插件表锁中毒");
        let entry = plugins
            .get_mut(id)
            .ok_or_else(|| InstallError::not_installed(langs, id))?;
        let listed = entry
            .listed
            .clone()
            .ok_or_else(|| InstallError::not_installed(langs, id))?;
        let result = match deployed {
            Ok(deployed) => {
                *entry = super::super::super::entry::Entry::running(listed, deployed);
                Ok(())
            }
            Err(error) => {
                *entry =
                    super::super::super::entry::Entry::containers_failed(listed, error.to_string());
                Err(error)
            }
        };
        drop(plugins);
        self.changed();
        result
    }
}
