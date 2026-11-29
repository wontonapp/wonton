//! 新建密码记录：已落地、待换、共享的一条。

use std::collections::BTreeMap;

use tokio::sync::watch;

use super::rules::{next_id, random_base32};
use super::{Created, PasswordError, PasswordStore, Record, SHARED_ID, State};

impl PasswordStore {
    /// `device` 是（设备 ID，设备名）：设备吊销按 ID 连带（ADR-0046），界面显示用名字。
    /// 已落地：网关验证的密码直接就能用（C16）。
    pub fn create(
        &self,
        plugin: &str,
        label: &str,
        device: Option<(&str, Option<&str>)>,
    ) -> Result<Created, PasswordError> {
        self.insert(plugin, label, device, None, State::Ready)
    }

    /// 核心生成值的待换：先落盘，命令成功才转正（C17）。
    pub(crate) fn create_pending(
        &self,
        plugin: &str,
        label: &str,
        device: Option<(&str, Option<&str>)>,
        value: String,
    ) -> Result<Created, PasswordError> {
        let created = self.insert(
            plugin,
            label,
            device,
            Some(value.clone()),
            State::PendingRotate { next: Some(value) },
        )?;
        Ok(created)
    }

    /// `generates` 的待换：值由应用自己出，成功前没有。
    pub(crate) fn create_generated_pending(
        &self,
        plugin: &str,
        label: &str,
        device: Option<(&str, Option<&str>)>,
    ) -> Result<Created, PasswordError> {
        self.insert(
            plugin,
            label,
            device,
            Some(String::new()),
            State::PendingRotate { next: None },
        )
    }

    fn insert(
        &self,
        plugin: &str,
        label: &str,
        device: Option<(&str, Option<&str>)>,
        value: Option<String>,
        state: State,
    ) -> Result<Created, PasswordError> {
        if label.trim().is_empty() || label.len() > 128 || label.contains(['\n', '\r']) {
            return Err(PasswordError::InvalidLabel);
        }
        let mut state_file = self.state.lock().expect("client password lock poisoned");
        let records = state_file.plugins.entry(plugin.to_owned()).or_default();
        let id = next_id(records);
        self.push_locked(plugin, records, id, label, device, value, state)?;
        self.save_locked(&state_file)?;
        let records = state_file.plugins.get(plugin).expect("刚插入的记录");
        let record = records.last().expect("刚插入的记录");
        Ok(Created {
            id: record.id.clone(),
            value: record.value.clone(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn push_locked(
        &self,
        plugin: &str,
        records: &mut Vec<Record>,
        id: String,
        label: &str,
        device: Option<(&str, Option<&str>)>,
        value: Option<String>,
        state: State,
    ) -> Result<(), PasswordError> {
        let value = value.unwrap_or_else(random_base32);
        records.push(Record {
            id: id.clone(),
            label: label.to_owned(),
            value,
            created_by_device: device.and_then(|(_, name)| name).map(str::to_owned),
            created_by: device.map(|(id, _)| id.to_owned()),
            viewed_by: BTreeMap::new(),
            state,
            pending: false,
        });
        self.guards
            .lock()
            .expect("client password guard lock poisoned")
            .insert((plugin.to_owned(), id), watch::channel(false).0);
        Ok(())
    }

    /// `per_client: false` 的唯一一条密码。已经有了时不新建（返回 `None`）。
    pub(crate) fn ensure_shared(
        &self,
        plugin: &str,
        label: &str,
        device: Option<(&str, Option<&str>)>,
        value: Option<String>,
        next: Option<String>,
    ) -> Result<Option<Created>, PasswordError> {
        if label.trim().is_empty() || label.len() > 128 || label.contains(['\n', '\r']) {
            return Err(PasswordError::InvalidLabel);
        }
        let mut state = self.state.lock().expect("client password lock poisoned");
        let records = state.plugins.entry(plugin.to_owned()).or_default();
        if records.iter().any(|record| record.id == SHARED_ID) {
            return Ok(None);
        }
        let state_value = State::PendingRotate { next: next.clone() };
        self.push_locked(
            plugin,
            records,
            SHARED_ID.to_owned(),
            label,
            device,
            value,
            state_value,
        )?;
        let value = records
            .iter()
            .find(|record| record.id == SHARED_ID)
            .map(|record| record.value.clone())
            .expect("刚插入共享密码");
        self.save_locked(&state)?;
        Ok(Some(Created {
            id: SHARED_ID.to_owned(),
            value,
        }))
    }
}
