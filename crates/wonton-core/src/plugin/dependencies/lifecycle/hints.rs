use super::super::{
    Connection, InstallError, Languages, Manifest, PluginId, PluginManager, PluginStatus, Provider,
    State, chosen, connection_to, declarations, high, reference, service,
};
use wonton_protocol::{BotRef, PluginHint, PluginHintCategory};

impl PluginManager {
    pub(in crate::plugin) fn dependency_hints(
        &self,
        manifest: &Manifest,
        langs: &Languages,
    ) -> Vec<PluginHint> {
        let providers = self.capability_providers();
        let (state, bots) = match self.dependencies.load().and_then(|state| {
            self.active_capability_bots(&manifest.id)
                .map(|bots| (state, bots))
        }) {
            Ok(scope) => scope,
            Err(error) => {
                return declarations(manifest)
                    .map(|capability| PluginHint {
                        category: PluginHintCategory::DependencyStopped,
                        detail: Some(error.to_string()),
                        provider: None,
                        capability: Some(capability.clone()),
                    })
                    .collect();
            }
        };
        let mut hints: Vec<PluginHint> = Vec::new();
        for capability in declarations(manifest) {
            for bot in std::iter::once(None).chain(bots.iter().map(Some)) {
                let provider = chosen(&state, &providers, &manifest.id, capability, bot);
                if let Some(hint) = self
                    .capability_dependency_hint(&state, manifest, capability, provider, bot, langs)
                    && !hints.iter().any(|previous| {
                        previous.category == hint.category
                            && previous.detail == hint.detail
                            && previous.capability == hint.capability
                            && previous.provider.as_ref().map(|p| &p.id)
                                == hint.provider.as_ref().map(|p| &p.id)
                    })
                {
                    hints.push(hint);
                }
            }
        }
        hints
    }

    fn capability_dependency_hint(
        &self,
        state: &State,
        manifest: &Manifest,
        capability: &str,
        provider: Option<&Provider>,
        bot: Option<&BotRef>,
        langs: &Languages,
    ) -> Option<PluginHint> {
        let (category, detail) = match provider {
            None => (
                if manifest.requires.iter().any(|name| name == capability) {
                    PluginHintCategory::DependencyStopped
                } else {
                    PluginHintCategory::WantsUnsatisfied
                },
                None,
            ),
            Some(provider) => match self.capability_dependency_connection(
                state,
                &manifest.id,
                provider,
                capability,
                bot,
                langs,
            ) {
                Err(error) => (
                    PluginHintCategory::DependencyStopped,
                    Some(error.to_string()),
                ),
                Ok(None) => (PluginHintCategory::ProviderNotConnected, None),
                Ok(Some(c)) if c.problem.is_some() => {
                    (PluginHintCategory::DependencyStopped, c.problem.clone())
                }
                Ok(Some(c))
                    if !c.ready
                        || !matches!(
                            provider.status,
                            PluginStatus::Running | PluginStatus::Degraded { .. }
                        )
                        || !service(&provider.listed.manifest, capability)
                            .is_some_and(|spec| provider.serving.contains(&spec.service)) =>
                {
                    (PluginHintCategory::DependencyStopped, None)
                }
                Ok(Some(_)) => return None,
            },
        };
        Some(PluginHint {
            category,
            detail,
            provider: provider.map(|p| reference(p, capability, langs)),
            capability: Some(capability.to_owned()),
        })
    }

    pub(super) fn capability_dependency_connection<'a>(
        &self,
        state: &'a State,
        consumer: &PluginId,
        provider: &Provider,
        capability: &str,
        bot: Option<&BotRef>,
        langs: &Languages,
    ) -> Result<Option<&'a Connection>, InstallError> {
        let target =
            self.capability_target_bot(state, consumer, &provider.id, capability, bot, langs)?;
        let target_name = target.as_ref().map(|bot| bot.bot.as_str());
        Ok(
            connection_to(state, consumer, &provider.id, capability, bot, target_name).or_else(
                || {
                    (bot.is_some() && !high(&provider.listed.manifest, capability))
                        .then(|| {
                            connection_to(
                                state,
                                consumer,
                                &provider.id,
                                capability,
                                None,
                                target_name,
                            )
                        })
                        .flatten()
                },
            ),
        )
    }

    pub(in crate::plugin) fn dependency_problem(
        &self,
        manifest: &Manifest,
        langs: &Languages,
    ) -> Option<String> {
        self.dependency_hints(manifest, langs)
            .into_iter()
            .find(|hint| {
                hint.capability
                    .as_ref()
                    .is_some_and(|capability| manifest.requires.contains(capability))
            })
            .map(|hint| {
                hint.detail.unwrap_or_else(|| match hint.provider {
                    Some(p) => crate::l10n::text(
                        langs,
                        "plugin-capability-stopped",
                        &[
                            ("provider", p.title.into()),
                            ("capability", hint.capability.unwrap_or_default().into()),
                        ],
                    ),
                    None => self
                        .capability_missing(hint.capability.as_deref().unwrap_or_default(), langs),
                })
            })
    }
}
