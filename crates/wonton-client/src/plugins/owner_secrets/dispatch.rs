//! 把主人的密钥操作分给列表、展开和收起。

use std::sync::Arc;

use wonton_protocol::{CoreError, PluginAction};

use super::super::{PluginsLink, lock};

impl PluginsLink {
    pub(crate) fn dispatch_owner_secrets(
        self: &Arc<Self>,
        action: PluginAction,
    ) -> Result<(), CoreError> {
        match action {
            PluginAction::ListOwnerSecrets { plugin_id } => self.list_owner_secrets(plugin_id),
            PluginAction::ShowOwnerSecret { plugin_id, name } => {
                return self.show_owner_secret(plugin_id, name);
            }
            PluginAction::HideOwnerSecret { plugin_id, name } => {
                self.hide_owner_secret(&plugin_id, &name)
            }
            PluginAction::DismissOwnerSecrets { plugin_id } => {
                let mut local = lock(&self.owner_secrets);
                if self
                    .view
                    .borrow()
                    .owner_secrets
                    .as_ref()
                    .is_some_and(|view| view.plugin_id == plugin_id)
                {
                    local.clear();
                    self.view.send_modify(|view| view.owner_secrets = None);
                }
            }
            _ => unreachable!("only owner secret actions are routed here"),
        }
        Ok(())
    }
}
