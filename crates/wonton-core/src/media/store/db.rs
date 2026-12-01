//! 开库、连接守卫，以及列和编号的搬运。
//!
//! 库文件是 `media.sqlite3`，WAL 与外键打开。连接只有一条，外面套 `Mutex` 串行化：写都是短事务，
//! 排队比连接池简单，也符合“核心保持薄”。

use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::Connection;
use serde::Serialize;
use serde::de::DeserializeOwned;
use wonton_protocol::media::TaskId;

use super::MediaStoreError;
use super::Store;
use super::schema::{classify, migrate};

const DB_FILE: &str = "media.sqlite3";

impl Store {
    /// 打开（或新建）`dir` 下的媒体库；目录不存在时建出来。
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, MediaStoreError> {
        let dir = dir.as_ref();
        let path = dir.join(DB_FILE);
        fs::create_dir_all(dir).map_err(|source| MediaStoreError::Io {
            path: dir.to_owned(),
            source,
        })?;
        let conn = Connection::open(&path).map_err(|source| MediaStoreError::Database {
            path: path.clone(),
            source,
        })?;
        // 换 journal_mode 要拿锁，第二个进程同时开库会撞 BUSY，超时先设。
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(|source| MediaStoreError::Database {
                path: path.clone(),
                source,
            })?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|source| classify(&path, source))?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|source| MediaStoreError::Database {
                path: path.clone(),
                source,
            })?;
        migrate(&conn, &path)?;
        Ok(Self {
            path,
            conn: Mutex::new(conn),
        })
    }

    /// 库文件路径。
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn conn(&self) -> Result<MutexGuard<'_, Connection>, MediaStoreError> {
        self.conn.lock().map_err(|_| MediaStoreError::Poisoned {
            path: self.path.clone(),
        })
    }

    pub(super) fn db_error(&self, source: rusqlite::Error) -> MediaStoreError {
        MediaStoreError::Database {
            path: self.path.clone(),
            source,
        }
    }

    pub(super) fn json(
        &self,
        column: &'static str,
        value: &impl Serialize,
    ) -> Result<String, MediaStoreError> {
        serde_json::to_string(value).map_err(|source| MediaStoreError::Json {
            path: self.path.clone(),
            column,
            source,
        })
    }

    pub(super) fn read_json<T: DeserializeOwned>(
        &self,
        column: &'static str,
        text: &str,
    ) -> Result<T, MediaStoreError> {
        serde_json::from_str(text).map_err(|source| MediaStoreError::Json {
            path: self.path.clone(),
            column,
            source,
        })
    }

    pub(super) fn parse_id(&self, raw: &str) -> Result<TaskId, MediaStoreError> {
        TaskId::parse_str(raw).map_err(|_| MediaStoreError::InvalidId {
            path: self.path.clone(),
            raw: raw.to_owned(),
        })
    }
}
