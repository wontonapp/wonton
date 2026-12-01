//! 取一个插件的密钥名单，结果按发起时的代次和序号算。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::super::api::READ_TIMEOUT;
use super::super::{PluginsLink, lock};
use super::problem::{connection_problem, problem};
use wonton_protocol::{OwnerPluginSecrets, OwnerSecretView, OwnerSecretsView};

impl PluginsLink {
    pub(super) fn list_owner_secrets(self: &Arc<Self>, plugin_id: String) {
        let mut local = lock(&self.owner_secrets);
        local.clear();
        let epoch = local.epoch;
        let generation = self.generation.load(Ordering::SeqCst);
        self.view.send_modify(|view| {
            view.owner_secrets = Some(OwnerSecretsView {
                plugin_id: plugin_id.clone(),
                loading: true,
                secrets: Vec::new(),
                problem: None,
            });
        });
        let link = Arc::clone(self);
        let task = self.runtime.spawn(async move {
            let fetched = match link.api() {
                Ok(api) => api
                    .get_detailed::<OwnerPluginSecrets>(
                        &["plugins", &plugin_id, "secrets"],
                        &[],
                        READ_TIMEOUT,
                    )
                    .await
                    .map_err(problem),
                Err(error) => Err(connection_problem(error)),
            };
            let mut local = lock(&link.owner_secrets);
            if local.epoch != epoch || !link.is_current(generation) {
                return;
            }
            local.list = None;
            link.view.send_modify(|view| {
                let Some(group) = view.owner_secrets.as_mut() else {
                    return;
                };
                group.loading = false;
                match fetched {
                    Ok(list) => {
                        group.secrets = list
                            .secrets
                            .into_iter()
                            .map(|secret| OwnerSecretView {
                                name: secret.name,
                                label: secret.label,
                                expanded: false,
                                loading: false,
                                value: None,
                                problem: None,
                            })
                            .collect();
                    }
                    Err(error) => group.problem = Some(error),
                }
            });
        });
        local.list = Some(task.abort_handle());
    }
}
