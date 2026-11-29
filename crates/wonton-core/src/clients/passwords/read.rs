//! 读口令值、摘要、快照和按设备列出的记录。

use super::lookup::{find, now_ms};
use super::{OWNER_TOKEN, PasswordError, PasswordStore, Snapshot, State};

impl PasswordStore {
    pub fn read(
        &self,
        plugin: &str,
        id: &str,
        device: Option<&str>,
    ) -> Result<String, PasswordError> {
        let mut state = self.state.lock().expect("client password lock poisoned");
        let record = state
            .plugins
            .get_mut(plugin)
            .and_then(|records| records.iter_mut().find(|record| record.id == id))
            .ok_or(PasswordError::NotFound)?;
        record
            .viewed_by
            .insert(device.unwrap_or(OWNER_TOKEN).to_owned(), now_ms());
        let value = record.value.clone();
        self.save_locked(&state)?;
        Ok(value)
    }

    pub(crate) fn summaries(
        &self,
        plugin: &str,
        device_name: impl Fn(&str) -> Option<String>,
    ) -> Result<Vec<wonton_protocol::PasswordSummary>, PasswordError> {
        let state = self
            .state
            .lock()
            .map_err(|error| PasswordError::Corrupt(error.to_string()))?;
        // Vec 的追加顺序就是创建顺序；删除后复用的 ID 不能拿来排序。
        Ok(state
            .plugins
            .get(plugin)
            .into_iter()
            .flatten()
            .map(|record| {
                let mut viewed: Vec<_> = record.viewed_by.iter().collect();
                viewed
                    .sort_by(|(a, time_a), (b, time_b)| time_b.cmp(time_a).then_with(|| a.cmp(b)));
                wonton_protocol::PasswordSummary {
                    id: record.id.clone(),
                    label: record.label.clone(),
                    created_by_device: record.created_by_device.clone(),
                    last_viewed_by: viewed
                        .into_iter()
                        .filter_map(|(id, _)| device_name(id))
                        .collect(),
                    pending: match record.state {
                        State::Ready => None,
                        State::PendingRevoke => Some(wonton_protocol::PendingOp::Revoke),
                        State::PendingRotate { .. } => Some(wonton_protocol::PendingOp::Rotate),
                    },
                }
            })
            .collect())
    }

    pub(crate) fn snapshot(&self, plugin: &str, id: &str) -> Result<Snapshot, PasswordError> {
        let state = self.state.lock().expect("client password lock poisoned");
        let record = find(&state, plugin, id)?;
        Ok(record.snapshot())
    }

    pub(crate) fn snapshots(&self, plugin: &str) -> Vec<Snapshot> {
        let state = self.state.lock().expect("client password lock poisoned");
        state
            .plugins
            .get(plugin)
            .map(|records| records.iter().map(|record| record.snapshot()).collect())
            .unwrap_or_default()
    }

    /// 这台设备建过或看过的密码，按插件分组。
    pub(crate) fn for_device(&self, device: &str) -> Vec<(String, String)> {
        let state = self.state.lock().expect("client password lock poisoned");
        let mut touched = Vec::new();
        for (plugin, records) in &state.plugins {
            for record in records {
                if record.created_by.as_deref() == Some(device)
                    || record.viewed_by.contains_key(device)
                {
                    touched.push((plugin.clone(), record.id.clone()));
                }
            }
        }
        touched
    }
}
