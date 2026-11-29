//! 口令存储文件的读取、打开与 0600 落盘。

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::{FILE_NAME, File, PasswordError, PasswordStore, State};

impl PasswordStore {
    pub fn open(data_dir: impl AsRef<Path>) -> Result<Self, PasswordError> {
        let path = data_dir.as_ref().join(FILE_NAME);
        let mut state: File = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|error| PasswordError::Corrupt(error.to_string()))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => File::default(),
            Err(error) => return Err(error.into()),
        };
        // C16 的 `pending: true` 是“吊销没完成”：读成待吊销，别当成已经落地。
        for records in state.plugins.values_mut() {
            for record in records.iter_mut() {
                if std::mem::take(&mut record.pending) && record.state == State::Ready {
                    record.state = State::PendingRevoke;
                }
            }
        }
        let store = Self {
            path,
            state: Arc::new(Mutex::new(state)),
            guards: Arc::new(Mutex::new(BTreeMap::new())),
            lingering: Arc::new(Mutex::new(Vec::new())),
        };
        store.ensure_mode()?;
        Ok(store)
    }

    pub(super) fn save_locked(&self, state: &File) -> Result<(), PasswordError> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| PasswordError::Corrupt("password path has no parent".to_owned()))?;
        fs::create_dir_all(parent)?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
        let tmp = self.path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(state)
            .map_err(|error| PasswordError::Corrupt(error.to_string()))?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        std::io::Write::write_all(&mut file, text.as_bytes())?;
        file.sync_all()?;
        fs::rename(tmp, &self.path)?;
        self.ensure_mode()
    }

    fn ensure_mode(&self) -> Result<(), PasswordError> {
        if self.path.exists() {
            fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}
