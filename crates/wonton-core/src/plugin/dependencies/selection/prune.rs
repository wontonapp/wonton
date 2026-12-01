//! 提供方升级后不再提供某项能力时，剪掉指向它的选择和连接，给使用方换提供方并重建。

use std::collections::BTreeSet;

use super::super::binding::Binding;
use super::super::{
    InstallError, Languages, Manifest, PluginId, PluginManager, chosen, connection, declarations,
    high, service,
};

impl PluginManager {
    pub(in crate::plugin) async fn prune_provider_capabilities(
        &self,
        manifest: &Manifest,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let providers = self.capability_providers();
        let consumers = self.capability_consumers();
        let before = self.dependencies.load()?;
        let affected: Vec<_> = consumers
            .iter()
            .flat_map(|consumer| {
                declarations(&consumer.manifest)
                    .filter(|capability| {
                        before
                            .selected
                            .get(consumer.manifest.id.as_str())
                            .and_then(|s| s.get(*capability))
                            .and_then(Binding::provider)
                            .or_else(|| before.defaults.get(*capability).map(String::as_str))
                            .is_some_and(|p| p == manifest.id.as_str())
                            && service(manifest, capability).is_none()
                    })
                    .map(|capability| (consumer.manifest.id.clone(), capability.clone()))
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut rebuilt: BTreeSet<_> = before
            .connections
            .iter()
            .filter(|c| {
                c.consumer_bot.is_some()
                    && c.provider == manifest.id.as_str()
                    && service(manifest, &c.capability).is_none()
            })
            .filter_map(|c| PluginId::parse(&c.consumer).ok())
            .collect();
        self.dependencies.change(|state| {
            state.connections.retain(|c| {
                c.provider != manifest.id.as_str() || service(manifest, &c.capability).is_some()
            });
            for selected in state.selected.values_mut() {
                selected.retain(|capability, id| {
                    id.provider() != Some(manifest.id.as_str())
                        || service(manifest, capability).is_some()
                });
            }
            for (capability, id) in &mut state.defaults {
                if id == manifest.id.as_str() && service(manifest, capability).is_none() {
                    *id = providers
                        .iter()
                        .find(|p| service(&p.listed.manifest, capability).is_some())
                        .map_or_else(String::new, |p| p.id.to_string());
                }
            }
            state.defaults.retain(|_, id| !id.is_empty());
            for (consumer, capability) in &affected {
                if let Some(provider) = providers.iter().find(|p| {
                    service(&p.listed.manifest, capability).is_some()
                        && (!high(&p.listed.manifest, capability)
                            || connection(state, consumer, &p.id, capability, None).is_some())
                }) && chosen(state, &providers, consumer, capability, None)
                    .is_none_or(|selected| selected.id != provider.id)
                {
                    state
                        .selected
                        .entry(consumer.to_string())
                        .or_default()
                        .insert(capability.clone(), Binding::Plugin(provider.id.to_string()));
                }
            }
        })?;
        let state = self.dependencies.load()?;
        for (consumer, capability) in affected {
            if let Some(provider) = chosen(&state, &providers, &consumer, &capability, None)
                && (!high(&provider.listed.manifest, &capability)
                    || connection(&state, &consumer, &provider.id, &capability, None).is_some())
            {
                self.connect_capability(&consumer, provider, &capability, langs, None)
                    .await?;
            }
            rebuilt.insert(consumer);
        }
        for consumer in rebuilt {
            self.rebuild_capability_consumer(&consumer, langs).await?;
        }
        Ok(())
    }
}
