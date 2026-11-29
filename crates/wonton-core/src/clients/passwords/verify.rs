//! 验证提交的值命中了哪条密码，并给出它的吊销信号。

use tokio::sync::watch;

use crate::secret::constant_time_eq;

use super::{PasswordError, PasswordStore, Snapshot};

impl PasswordStore {
    /// 这条密码（不论待换还是待吊销）的当前值是否是这个；待换时旧值仍算数。
    pub fn authenticate(
        &self,
        plugin: &str,
        supplied: &str,
    ) -> Result<Option<watch::Receiver<bool>>, PasswordError> {
        let state = self.state.lock().expect("client password lock poisoned");
        let Some(records) = state.plugins.get(plugin) else {
            return Ok(None);
        };
        let Some(record) = records
            .iter()
            .find(|record| constant_time_eq(&record.value, supplied))
        else {
            return Ok(None);
        };
        let key = (plugin.to_owned(), record.id.clone());
        let mut guards = self
            .guards
            .lock()
            .expect("client password guard lock poisoned");
        Ok(Some(
            guards
                .entry(key)
                .or_insert_with(|| watch::channel(false).0)
                .subscribe(),
        ))
    }

    /// 值命中的那条记录和它的吊销信号（`credentials` 要在应用里验证，得知道记录 ID）。
    pub(crate) fn match_password(
        &self,
        plugin: &str,
        supplied: &str,
    ) -> Result<Option<(Snapshot, watch::Receiver<bool>)>, PasswordError> {
        let state = self.state.lock().expect("client password lock poisoned");
        let Some(records) = state.plugins.get(plugin) else {
            return Ok(None);
        };
        let Some(record) = records
            .iter()
            .find(|record| constant_time_eq(&record.value, supplied))
        else {
            return Ok(None);
        };
        let snapshot = record.snapshot();
        let key = (plugin.to_owned(), record.id.clone());
        drop(state);
        let mut guards = self
            .guards
            .lock()
            .expect("client password guard lock poisoned");
        let revoke = guards
            .entry(key)
            .or_insert_with(|| watch::channel(false).0)
            .subscribe();
        Ok(Some((snapshot, revoke)))
    }
}
