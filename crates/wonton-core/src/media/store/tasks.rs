//! 任务的建立、存取与列表查询。
//!
//! `save_task` 只写任务行，条目由 `create_task`、`enqueue_items`、`save_item` 单独写。

use rusqlite::types::Value;
use rusqlite::{OptionalExtension, params, params_from_iter};
use wonton_protocol::media::{MediaTask, TaskId, TaskKind, TaskState, TaskTarget};

use super::MediaStoreError;
use super::Store;
use super::schema::{TaskRow, row_to_task};
use super::task_rows::kind_raw;

impl Store {
    /// 存一条任务；上传的逐项条目和目标一起落库，目标列里只留空的条目表。
    pub fn create_task(&self, task: &MediaTask) -> Result<(), MediaStoreError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        self.insert_task(&tx, task)?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(())
    }

    /// 存一条重试出来的任务（`retry_of` 有值）；那个任务已经重试过就不再存，回早先那条。查和存在同一个
    /// 事务里，连点两次重试也只有一条。
    pub fn create_retry(&self, task: &MediaTask) -> Result<MediaTask, MediaStoreError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        let earlier: Option<String> = tx
            .query_row(
                "SELECT id FROM tasks WHERE retry_of = ? LIMIT 1",
                params![task.retry_of.map(|id| id.to_string())],
                |row| row.get(0),
            )
            .optional()
            .map_err(|source| self.db_error(source))?;
        if let Some(earlier) = earlier {
            drop(tx);
            drop(conn);
            return self.task_any(self.parse_id(&earlier)?);
        }
        self.insert_task(&tx, task)?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(task.clone())
    }

    /// 按人读一条任务；不是这个人的行当作没有。
    pub fn task(&self, person: &str, id: TaskId) -> Result<Option<MediaTask>, MediaStoreError> {
        let conn = self.conn()?;
        match self.task_row(&conn, person, id)? {
            Some(row) => Ok(Some(self.assemble_task(&conn, row)?)),
            None => Ok(None),
        }
    }

    /// 列任务；`person` 为空列所有人的，`kind`/`state` 为空不筛。
    pub fn tasks(
        &self,
        person: Option<&str>,
        kind: Option<&TaskKind>,
        state: Option<&TaskState>,
    ) -> Result<Vec<MediaTask>, MediaStoreError> {
        let conn = self.conn()?;
        let mut sql = String::from(
            "SELECT id, person, device, kind, target, state, progress, retry_count, retry_of,
                    created_at, partial_failures, next_attempt_at FROM tasks",
        );
        let mut filters: Vec<&str> = Vec::new();
        let mut values: Vec<Value> = Vec::new();
        if let Some(person) = person {
            filters.push("person = ?");
            values.push(Value::Text(person.to_owned()));
        }
        if let Some(kind) = kind {
            filters.push("kind = ?");
            values.push(Value::Text(kind_raw(kind).to_owned()));
        }
        if let Some(state) = state {
            filters.push("state_tag = ?");
            values.push(Value::Text(state.as_str().to_owned()));
        }
        if !filters.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&filters.join(" AND "));
        }
        sql.push_str(" ORDER BY created_at, id");
        let mut stmt = conn.prepare(&sql).map_err(|source| self.db_error(source))?;
        let rows: Vec<TaskRow> = stmt
            .query_map(params_from_iter(values), row_to_task)
            .map_err(|source| self.db_error(source))?
            .collect::<Result<_, _>>()
            .map_err(|source| self.db_error(source))?;
        rows.into_iter()
            .map(|row| self.assemble_task(&conn, row))
            .collect()
    }

    /// 回写任务的状态、进度等普通字段；只有库里的状态仍是 `expected`、`retry_count` 仍是
    /// `expected_retry_count` 才写，返回是否落上。
    ///
    /// 比较条件交给调用方：读到什么就原样传什么，落不上说明被别处改了，重读再来。带上计数是为了两次
    /// 同时到达、都会计数的失败不会只记一次、也不会互相顶掉 `next_attempt_at`（`rate_limited` 这种不计数的不受保护）。
    /// **不写逐项条目**：`target` 里带的 `UploadItem` 会被忽略，条目只认 `create_task`、`enqueue_items`、
    /// `save_item` 写的行。改了某一项要另外调 [`Self::save_item`]。
    /// `next_attempt_at` 也不校验状态，由服务层维持“只在 `WaitingNetwork` 时有值”。
    pub fn save_task(
        &self,
        task: &MediaTask,
        expected: &TaskState,
        expected_retry_count: u8,
    ) -> Result<bool, MediaStoreError> {
        let conn = self.conn()?;
        let target = match &task.target {
            TaskTarget::Upload(_) => TaskTarget::Upload(Vec::new()),
            other => other.clone(),
        };
        let changed = conn
            .execute(
                "UPDATE tasks SET device = ?, kind = ?, target = ?, state = ?, state_tag = ?,
                                  progress = ?, retry_count = ?, retry_of = ?, created_at = ?,
                                  partial_failures = ?, next_attempt_at = ?
                 WHERE id = ? AND person = ? AND state_tag = ? AND retry_count = ?",
                params![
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
                    task.id.to_string(),
                    task.person,
                    expected.as_str(),
                    expected_retry_count,
                ],
            )
            .map_err(|source| self.db_error(source))?;
        Ok(changed > 0)
    }

    /// 按编号读任务，不按人分；没有报 `TaskNotFound`。服务层手里只有任务号时用它。
    pub fn task_any(&self, id: TaskId) -> Result<MediaTask, MediaStoreError> {
        let conn = self.conn()?;
        match self.task_any_row(&conn, id)? {
            Some(row) => self.assemble_task(&conn, row),
            None => Err(MediaStoreError::TaskNotFound {
                path: self.path.clone(),
                task: id,
            }),
        }
    }

    /// 等网络、到点该重试的任务，按到点先后。
    pub fn due_tasks(&self, at: u64) -> Result<Vec<MediaTask>, MediaStoreError> {
        let conn = self.conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, person, device, kind, target, state, progress, retry_count, retry_of,
                        created_at, partial_failures, next_attempt_at FROM tasks
                 WHERE state_tag = ? AND next_attempt_at <= ? ORDER BY next_attempt_at, id",
            )
            .map_err(|source| self.db_error(source))?;
        let rows: Vec<TaskRow> = stmt
            .query_map(
                params![TaskState::WaitingNetwork.as_str(), at as i64],
                row_to_task,
            )
            .map_err(|source| self.db_error(source))?
            .collect::<Result<_, _>>()
            .map_err(|source| self.db_error(source))?;
        rows.into_iter()
            .map(|row| self.assemble_task(&conn, row))
            .collect()
    }
}
