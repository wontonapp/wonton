//! 正在取预览的插件：去重和排队状态。

use wonton_protocol::StoreUpdateState;

use super::super::PluginsLink;
use super::confirm::confirmation_preview;

impl PluginsLink {
    pub(super) fn now_in_flight(&self, key: &str) -> bool {
        let view = self.view.borrow();
        let confirmed = view
            .confirmation
            .as_ref()
            .is_some_and(|confirmation| confirmation_preview(confirmation).id == key);
        confirmed
            || view.pending.iter().any(|pending| pending == key)
            || view.update_batch.as_ref().is_some_and(|batch| {
                batch.items.iter().any(|item| {
                    item.app.plugin_id == key
                        && matches!(
                            item.state,
                            StoreUpdateState::Queued | StoreUpdateState::Checking
                        )
                })
            })
            || view
                .tasks
                .iter()
                .any(|task| task.id == key && task.state.in_progress())
            || self
                .queued_confirmations()
                .lock()
                .expect("the confirmations lock never panics")
                .iter()
                .any(|confirmation| confirmation_preview(confirmation).id == key)
    }

    pub(super) fn begin_pending(&self, key: &str) {
        self.view.send_modify(|view| {
            if !view.pending.iter().any(|pending| pending == key) {
                view.pending.push(key.to_owned());
            }
        });
    }

    pub(super) fn finish_pending(&self, key: &str) {
        self.view
            .send_modify(|view| view.pending.retain(|pending| pending != key));
    }
}
