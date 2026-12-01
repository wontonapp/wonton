//! 提供方被移除时清掉指向它的选择、默认和连接，并给受影响的使用方重新选提供方、重建。

use std::collections::BTreeSet;

use super::super::binding::Binding;
use super::super::{
    InstallError, Languages, PluginId, PluginManager, Provider, chosen, connection, declarations,
    high, service,
};

impl PluginManager {
    pub(in crate::plugin) async fn remove_capability_records(
        &self,
        id: &PluginId,
        removing: &[PluginId],
        approve_connections: bool,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let before = self.dependencies.load()?;
        let providers: Vec<_> = self
            .capability_providers()
            .into_iter()
            .filter(|p| !removing.contains(&p.id))
            .collect();
        let consumers = self.capability_consumers();
        let affected: Vec<_> = consumers
            .iter()
            .filter(|c| !removing.contains(&c.manifest.id))
            .flat_map(|consumer| {
                declarations(&consumer.manifest)
                    .filter(|capability| {
                        before
                            .selected
                            .get(consumer.manifest.id.as_str())
                            .and_then(|s| s.get(*capability))
                            .and_then(Binding::provider)
                            .or_else(|| before.defaults.get(*capability).map(String::as_str))
                            .is_some_and(|p| removing.iter().any(|removed| removed.as_str() == p))
                    })
                    .map(|capability| (consumer.manifest.id.clone(), capability.clone()))
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut rebuilt: BTreeSet<_> = before
            .connections
            .iter()
            .filter(|c| {
                c.consumer_bot.is_some() && removing.iter().any(|id| id.as_str() == c.provider)
            })
            .filter_map(|c| PluginId::parse(&c.consumer).ok())
            .filter(|consumer| !removing.contains(consumer))
            .collect();
        self.prune_removed_capability_state(id, removing, &providers)?;
        let state = self.dependencies.load()?;
        let mut failure: Option<InstallError> = None;
        for (consumer, capability) in affected {
            if let Some(provider) = chosen(&state, &providers, &consumer, &capability, None)
                && (approve_connections
                    || !high(&provider.listed.manifest, &capability)
                    || connection(&state, &consumer, &provider.id, &capability, None).is_some())
                && let Err(error) = self
                    .connect_capability(&consumer, provider, &capability, langs, None)
                    .await
            {
                failure = Some(match failure {
                    Some(previous) => error.with_note(langs, &previous.to_string()),
                    None => error,
                });
            }
            rebuilt.insert(consumer);
        }
        for consumer in rebuilt {
            if let Err(error) = self.rebuild_capability_consumer(&consumer, langs).await {
                failure = Some(match failure {
                    Some(previous) => error.with_note(langs, &previous.to_string()),
                    None => error,
                });
            }
        }
        self.changed();
        failure.map_or(Ok(()), Err)
    }

    fn prune_removed_capability_state(
        &self,
        id: &PluginId,
        removing: &[PluginId],
        providers: &[Provider],
    ) -> Result<(), InstallError> {
        self.dependencies.change(|state| {
            state
                .connections
                .retain(|c| c.consumer != id.as_str() && c.provider != id.as_str());
            state.selected.retain(|scope, _| {
                scope != id.as_str()
                    && !scope
                        .strip_prefix(id.as_str())
                        .is_some_and(|suffix| suffix.starts_with('/'))
            });
            for selected in state.selected.values_mut() {
                selected.retain(|_, p| {
                    !removing
                        .iter()
                        .any(|removed| Some(removed.as_str()) == p.provider())
                });
            }
            state.providers.retain(|p| p != id.as_str());
            for (capability, selected) in &mut state.defaults {
                if removing.iter().any(|removed| removed.as_str() == selected) {
                    *selected = providers
                        .iter()
                        .find(|p| service(&p.listed.manifest, capability).is_some())
                        .map_or_else(String::new, |p| p.id.to_string());
                }
            }
            state.defaults.retain(|_, id| !id.is_empty());
        })
    }
}
