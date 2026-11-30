//! 设备变了就丢掉旧 SQLite 存储。

use std::path::PathBuf;

use matrix_sdk::ruma::DeviceId;

use super::{SessionConfig, StoreConfig};
use crate::{Error, Result};

/// 设备变了就丢掉旧 SQLite 存储，返回要写入新设备号的标记文件。
pub(super) async fn reconcile_store(
    config: &SessionConfig,
    device_id: &DeviceId,
) -> Result<Option<PathBuf>> {
    let StoreConfig::Sqlite { path, .. } = &config.store else {
        return Ok(None);
    };
    let marker = path.with_extension("device");
    let previous = match tokio::fs::read_to_string(&marker).await {
        Ok(previous) => Some(previous),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(Error::Upstream(format!(
                "读取 Matrix 设备标记失败：{error}"
            )));
        }
    };
    let old_store = path.exists()
        && previous
            .as_deref()
            .is_none_or(|value| value.trim() != device_id.as_str());
    if old_store {
        match tokio::fs::remove_dir_all(path).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(Error::Upstream(format!(
                    "清理旧设备的 Matrix 存储失败：{error}"
                )));
            }
        }
    }
    Ok(Some(marker))
}

#[cfg(test)]
mod tests {
    use super::*;
    use matrix_sdk::ruma::OwnedDeviceId;

    #[tokio::test]
    async fn a_changed_device_clears_the_previous_matrix_store() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("matrix");
        std::fs::create_dir(&store).unwrap();
        std::fs::write(store.join("state"), b"old").unwrap();
        let marker = store.with_extension("device");
        std::fs::write(&marker, "old-device").unwrap();
        let config = SessionConfig {
            homeserver_url: "http://matrix.wonton.localhost".to_owned(),
            device_name: "Bot".to_owned(),
            store: StoreConfig::Sqlite {
                path: store.clone(),
                passphrase: None,
            },
            proxy: None,
        };
        let device = OwnedDeviceId::from("new-device");
        let written = reconcile_store(&config, &device).await.unwrap();
        assert_eq!(written, Some(marker));
        assert!(!store.exists(), "旧设备的存储应被删除");
    }

    #[tokio::test]
    async fn a_store_without_a_device_marker_is_treated_as_old() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("matrix");
        std::fs::create_dir(&store).unwrap();
        let config = SessionConfig {
            homeserver_url: "http://matrix.wonton.localhost".to_owned(),
            device_name: "Bot".to_owned(),
            store: StoreConfig::Sqlite {
                path: store.clone(),
                passphrase: None,
            },
            proxy: None,
        };
        let device = OwnedDeviceId::from("new-device");
        reconcile_store(&config, &device).await.unwrap();
        assert!(!store.exists());
    }
}
