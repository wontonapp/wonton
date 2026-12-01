//! 媒体任务、播放会话、队列与配额账本的 SQLite 存储（ADR-0113 第 3 节）。
//!
//! 写和按编号读都带 `person`，按人隔离在这里做；只有 `tasks(None)`、`sessions(None)` 是列所有人的，
//! `task_any` 是服务层手里只有任务号时的入口。
//! 带枚举的列（种类、目标、状态、逐项状态、播放计划）按 JSON 文本存，其余拆列；上传的逐项进度是单独
//! 一张表，改偏移只写一行，不重写整个任务。
//!
//! 库文件是 `media.sqlite3`，WAL 与外键打开。连接只有一条，外面套 `Mutex` 串行化：写都是短事务，
//! 排队比连接池简单，也符合“核心保持薄”。
//!
//! 门面：对外只留类型和入口，其余按职责分在下面的模块里——开库与连接、队列、两本配额账、
//! 任务与逐项条目、播放会话与换曲的比较写、提供方绑定、到设备的命令。

use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::Connection;
use wonton_protocol::media::{PlaybackSessionId, TaskId};

mod commands;
mod db;
mod items;
mod ledger;
mod queue;
mod quota;
mod routes;
mod schema;
mod sessions;
mod switch;
mod task_rows;
mod tasks;

pub use commands::AckState;
pub use ledger::Ledger;
pub use routes::UploadBinding;
#[cfg(test)]
pub(crate) use schema::CURRENT_VERSION;
pub use sessions::StoredSession;

/// 每人在每个提供方上的上传上限。ADR-0113 第 3 节没定值，按 100 GiB 收。
pub const DEFAULT_PROVIDER_UPLOAD_LIMIT: u64 = 100 * 1024 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum MediaStoreError {
    #[error("读写媒体库 {path} 失败：{source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("媒体库 {path} 不是可用的 SQLite 数据库：{source}")]
    Corrupt {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("媒体库 {path} 操作失败：{source}")]
    Database {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("媒体库 {path} 的行不是合法 JSON（{column}）：{source}")]
    Json {
        path: PathBuf,
        column: &'static str,
        #[source]
        source: serde_json::Error,
    },
    #[error("媒体库 {path} 里的编号 {raw} 不合法")]
    InvalidId { path: PathBuf, raw: String },
    #[error("媒体库 {path} 的写锁被上一次 panic 弄坏了")]
    Poisoned { path: PathBuf },
    #[error("媒体库 {path} 里没有任务 {task}")]
    TaskNotFound { path: PathBuf, task: TaskId },
    #[error("媒体库 {path} 里的任务 {task} 是下载，不能加条目")]
    TaskNotUpload { path: PathBuf, task: TaskId },
    #[error("媒体库 {path} 里没有这条播放会话 {session}")]
    SessionNotFound {
        path: PathBuf,
        session: PlaybackSessionId,
    },
    #[error("媒体库 {path} 里 {person} 已经有一条活动会话")]
    ActiveSessionExists { path: PathBuf, person: String },
    #[error("配额 {ledger} 超限：已用 {used}，上限 {limit}，这次要 {want}")]
    QuotaExceeded {
        ledger: &'static str,
        used: u64,
        limit: u64,
        want: u64,
    },
    #[error("配额用量溢出：已用 {used}，这次要 {want}")]
    QuotaOverflow { used: u64, want: u64 },
    #[error("离线的配额按设备记，要指定设备")]
    MissingDevice,
    #[error("上传的配额按提供方记，要指定提供方")]
    MissingProvider,
    #[error(
        "媒体库 {path} 的结构版本是 {found}，核心认的是 {supported}；有外部用户之前不迁移，删掉这个库重建"
    )]
    UnsupportedVersion {
        path: PathBuf,
        found: i64,
        supported: i64,
    },
}

#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    conn: Mutex<Connection>,
}
