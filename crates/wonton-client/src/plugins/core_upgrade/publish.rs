use super::super::{PluginsLink, lock};
use super::local::now_ms;

impl PluginsLink {
    pub(super) fn publish_core_upgrade(&self) {
        let view = lock(&self.upgrade).view(now_ms());
        self.view.send_if_modified(|plugins| {
            let changed = plugins.core_upgrade != view;
            plugins.core_upgrade = view;
            Self::derive(plugins) | changed
        });
    }
}
