//! 吊销、换值的状态流转与插件级记录的增删。

use super::lookup::find_mut;
use super::{PasswordError, PasswordStore, State};

impl PasswordStore {
    /// 落盘“待吊销”；成功后由 [`Self::finish_revoke`] 删除。
    pub(crate) fn begin_revoke(&self, plugin: &str, id: &str) -> Result<(), PasswordError> {
        let mut state = self.state.lock().expect("client password lock poisoned");
        let record = find_mut(&mut state, plugin, id)?;
        if record.state == State::PendingRevoke {
            return Ok(());
        }
        record.state = State::PendingRevoke;
        self.save_locked(&state)
    }

    /// 落盘“待换值”；`next` 为 `None` 时下次 `rotate` 自己生成。
    pub(crate) fn begin_rotate(
        &self,
        plugin: &str,
        id: &str,
        next: Option<String>,
    ) -> Result<(), PasswordError> {
        let mut state = self.state.lock().expect("client password lock poisoned");
        let record = find_mut(&mut state, plugin, id)?;
        record.state = State::PendingRotate { next };
        self.save_locked(&state)
    }

    /// 吊销执行成功：先置守卫断开已升级的连接，再删记录。
    pub(crate) fn finish_revoke(
        &self,
        plugin: &str,
        id: &str,
        ends_sessions: bool,
    ) -> Result<(), PasswordError> {
        let mut state = self.state.lock().expect("client password lock poisoned");
        let records = state
            .plugins
            .get_mut(plugin)
            .ok_or(PasswordError::NotFound)?;
        let index = records
            .iter()
            .position(|record| record.id == id)
            .ok_or(PasswordError::NotFound)?;
        records.remove(index);
        self.save_locked(&state)?;
        let sender = self
            .guards
            .lock()
            .expect("client password guard lock poisoned")
            .remove(&(plugin.to_owned(), id.to_owned()));
        if let Some(sender) = sender {
            if ends_sessions {
                sender.send_replace(true);
            } else {
                // 应用自己维持登录：留着信号，已升级的连接不断。连接早就断了的不留。
                let mut lingering = self
                    .lingering
                    .lock()
                    .expect("client password guard lock poisoned");
                lingering.retain(|sender| sender.receiver_count() > 0);
                lingering.push(sender);
            }
        }
        Ok(())
    }

    /// 换值执行成功：待换的新值生效（应用自己生成时用 `generated`），状态回到已落地。
    /// `ends_sessions` 时置守卫断开已升级的连接；新连接用新值换一个新守卫。
    pub(crate) fn finish_rotate(
        &self,
        plugin: &str,
        id: &str,
        generated: Option<String>,
        ends_sessions: bool,
    ) -> Result<(), PasswordError> {
        let mut state = self.state.lock().expect("client password lock poisoned");
        let record = find_mut(&mut state, plugin, id)?;
        let State::PendingRotate { next } = &record.state else {
            return Ok(());
        };
        if let Some(value) = next.clone().or(generated) {
            record.value = value;
        }
        record.state = State::Ready;
        self.save_locked(&state)?;
        if ends_sessions {
            self.end_sessions(plugin, id);
        }
        Ok(())
    }

    /// 断掉这条密码已经升级的连接，下一个请求重新建守卫。
    fn end_sessions(&self, plugin: &str, id: &str) {
        let sender = self
            .guards
            .lock()
            .expect("client password guard lock poisoned")
            .remove(&(plugin.to_owned(), id.to_owned()));
        if let Some(sender) = sender {
            sender.send_replace(true);
        }
    }

    /// 网关验证的密码没有命令：一步落盘、置守卫、删除。
    pub fn revoke(&self, plugin: &str, id: &str) -> Result<(), PasswordError> {
        self.begin_revoke(plugin, id)?;
        self.finish_revoke(plugin, id, true)
    }

    pub fn remove_plugin(&self, plugin: &str) -> Result<(), PasswordError> {
        let mut state = self.state.lock().expect("client password lock poisoned");
        state.issued.remove(plugin);
        if let Some(records) = state.plugins.remove(plugin) {
            let guards = self
                .guards
                .lock()
                .expect("client password guard lock poisoned");
            for record in records {
                if let Some(sender) = guards.get(&(plugin.to_owned(), record.id)) {
                    sender.send_replace(true);
                }
            }
        }
        self.save_locked(&state)
    }

    /// 这个插件成功发过一次密码没有。
    pub(crate) fn issued(&self, plugin: &str) -> bool {
        self.state
            .lock()
            .expect("client password lock poisoned")
            .issued
            .contains(plugin)
    }

    pub(crate) fn mark_issued(&self, plugin: &str) -> Result<(), PasswordError> {
        let mut state = self.state.lock().expect("client password lock poisoned");
        if state.issued.insert(plugin.to_owned()) {
            self.save_locked(&state)?;
        }
        Ok(())
    }
}
