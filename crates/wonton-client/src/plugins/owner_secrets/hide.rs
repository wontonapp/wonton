//! 收起一个密钥，以及换服务器或换插件时清掉整组。

use super::super::{PluginsLink, lock};

impl PluginsLink {
    pub(super) fn hide_owner_secret(&self, plugin_id: &str, name: &str) {
        let mut local = lock(&self.owner_secrets);
        if !self
            .view
            .borrow()
            .owner_secrets
            .as_ref()
            .is_some_and(|group| group.plugin_id == plugin_id)
        {
            return;
        }
        if let Some((_, task)) = local.rows.remove(name) {
            task.abort();
        }
        self.view.send_modify(|view| {
            if let Some(row) = view
                .owner_secrets
                .as_mut()
                .and_then(|group| group.secrets.iter_mut().find(|row| row.name == name))
            {
                row.expanded = false;
                row.loading = false;
                row.value = None;
                row.problem = None;
            }
        });
    }

    pub(in crate::plugins) fn forget_owner_secrets(&self) {
        let mut local = lock(&self.owner_secrets);
        local.clear();
        self.view
            .send_if_modified(|view| view.owner_secrets.take().is_some());
    }
}
