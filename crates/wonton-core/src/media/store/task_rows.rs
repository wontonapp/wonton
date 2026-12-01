//! 任务行的插入、查询与整条装配。

use rusqlite::{Connection, OptionalExtension, params};
use wonton_protocol::media::{MediaTask, TaskId, TaskKind, TaskTarget};

use super::MediaStoreError;
use super::Store;
use super::schema::{TaskRow, row_to_task};

impl Store {
    pub(super) fn insert_task(
        &self,
        tx: &rusqlite::Transaction<'_>,
        task: &MediaTask,
    ) -> Result<(), MediaStoreError> {
        let target = match &task.target {
            TaskTarget::Upload(_) => TaskTarget::Upload(Vec::new()),
            other => other.clone(),
        };
        tx.execute(
            "INSERT INTO tasks (id, person, device, kind, target, state, state_tag, progress,
                                retry_count, retry_of, created_at, partial_failures, next_attempt_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                task.id.to_string(),
                task.person,
                task.device,
                kind_raw(&task.kind),
                self.json("target", &target)?,
                self.json("state", &task.state)?,
                task.state.as_str(),
                self.json("progress", &task.progress)?,
                task.retry_count,
                task.retry_of.map(|id| id.to_string()),
                task.created_at,
                self.json("partial_failures", &task.partial_failures)?,
                task.next_attempt_at,
            ],
        )
        .map_err(|source| self.db_error(source))?;
        if let TaskTarget::Upload(items) = &task.target {
            self.insert_items(tx, &task.person, task.id, items, 0)?;
        }
        Ok(())
    }

    pub(super) fn task_row(
        &self,
        conn: &Connection,
        person: &str,
        id: TaskId,
    ) -> Result<Option<TaskRow>, MediaStoreError> {
        conn.query_row(
            "SELECT id, person, device, kind, target, state, progress, retry_count, retry_of,
                    created_at, partial_failures, next_attempt_at FROM tasks WHERE id = ? AND person = ?",
            params![id.to_string(), person],
            row_to_task,
        )
        .optional()
        .map_err(|source| self.db_error(source))
    }

    pub(super) fn task_any_row(
        &self,
        conn: &Connection,
        id: TaskId,
    ) -> Result<Option<TaskRow>, MediaStoreError> {
        conn.query_row(
            "SELECT id, person, device, kind, target, state, progress, retry_count, retry_of,
                    created_at, partial_failures, next_attempt_at FROM tasks WHERE id = ?",
            params![id.to_string()],
            row_to_task,
        )
        .optional()
        .map_err(|source| self.db_error(source))
    }

    pub(super) fn assemble_task(
        &self,
        conn: &Connection,
        row: TaskRow,
    ) -> Result<MediaTask, MediaStoreError> {
        let mut target: TaskTarget = self.read_json("target", &row.target)?;
        if let TaskTarget::Upload(items) = &mut target {
            *items = self.items(conn, &row.person, &row.id)?;
        }
        Ok(MediaTask {
            id: self.parse_id(&row.id)?,
            kind: kind_from_raw(&row.kind),
            person: row.person,
            device: row.device,
            target,
            state: self.read_json("state", &row.state)?,
            progress: self.read_json("progress", &row.progress)?,
            // 上限远到不了；真被外部写大了就夹住，不回转。
            retry_count: u8::try_from(row.retry_count).unwrap_or(u8::MAX),
            retry_of: row
                .retry_of
                .as_deref()
                .map(|raw| self.parse_id(raw))
                .transpose()?,
            created_at: row.created_at as u64,
            next_attempt_at: row.next_attempt_at.map(|value| value as u64),
            partial_failures: self.read_json("partial_failures", &row.partial_failures)?,
        })
    }
}

/// 种类按原值存（没有载荷），筛选直接比字符串；带载荷的状态才走 JSON。
pub(super) fn kind_raw(kind: &TaskKind) -> &str {
    match kind {
        TaskKind::Upload => "upload",
        TaskKind::Download => "download",
        TaskKind::Other(raw) => raw,
    }
}

pub(super) fn kind_from_raw(raw: &str) -> TaskKind {
    match raw {
        "upload" => TaskKind::Upload,
        "download" => TaskKind::Download,
        other => TaskKind::Other(other.to_owned()),
    }
}
