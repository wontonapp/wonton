//! 展开一个密钥并取它的值，晚到的旧响应丢掉。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_l10n::l10n;
use wonton_protocol::{CoreError, OwnerPluginSecretValue};

use super::super::api::READ_TIMEOUT;
use super::super::{PluginsLink, lock};
use super::problem::{connection_problem, problem};
use crate::l10n::{CATALOG, language};

impl PluginsLink {
    pub(super) fn show_owner_secret(
        self: &Arc<Self>,
        plugin_id: String,
        name: String,
    ) -> Result<(), CoreError> {
        let mut local = lock(&self.owner_secrets);
        let listed = self
            .view
            .borrow()
            .owner_secrets
            .as_ref()
            .is_some_and(|group| {
                group.plugin_id == plugin_id && group.secrets.iter().any(|row| row.name == name)
            });
        if !listed {
            return Err(CoreError::InvalidInput {
                reason: l10n!(
                    CATALOG,
                    language(),
                    "plugins-owner-secret-not-listed",
                    name = name.as_str()
                ),
            });
        }
        if let Some((_, task)) = local.rows.remove(&name) {
            task.abort();
        }
        local.request += 1;
        let request = local.request;
        let epoch = local.epoch;
        let generation = self.generation.load(Ordering::SeqCst);
        self.view.send_modify(|view| {
            let row = view
                .owner_secrets
                .as_mut()
                .unwrap()
                .secrets
                .iter_mut()
                .find(|row| row.name == name)
                .unwrap();
            row.expanded = true;
            row.loading = true;
            row.value = None;
            row.problem = None;
        });
        let link = Arc::clone(self);
        let secret_name = name.clone();
        let task =
            self.runtime.spawn(async move {
                let fetched = match link.api() {
                    Ok(api) => api
                        .get_detailed::<OwnerPluginSecretValue>(
                            &["plugins", &plugin_id, "secrets", &secret_name],
                            &[],
                            READ_TIMEOUT,
                        )
                        .await
                        .map_err(problem),
                    Err(error) => Err(connection_problem(error)),
                };
                let mut local = lock(&link.owner_secrets);
                if local.epoch != epoch
                    || !link.is_current(generation)
                    || !local
                        .rows
                        .get(&secret_name)
                        .is_some_and(|(current, _)| *current == request)
                {
                    return;
                }
                local.rows.remove(&secret_name);
                link.view.send_modify(|view| {
                    let Some(row) = view.owner_secrets.as_mut().and_then(|group| {
                        group.secrets.iter_mut().find(|row| row.name == secret_name)
                    }) else {
                        return;
                    };
                    row.loading = false;
                    match fetched {
                        Ok(secret) => row.value = Some(secret.value),
                        Err(error) => row.problem = Some(error),
                    }
                });
            });
        local.rows.insert(name, (request, task.abort_handle()));
        Ok(())
    }
}
