//! 上传任务的逐项条目：单独一张表，改一项的偏移只写一行。

use rusqlite::{Connection, OptionalExtension, params};
use wonton_protocol::media::{TaskId, UploadItem};

use super::MediaStoreError;
use super::Store;

impl Store {
    /// 往上传任务末尾加条目。
    pub fn enqueue_items(
        &self,
        person: &str,
        task: TaskId,
        items: &[UploadItem],
    ) -> Result<(), MediaStoreError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        let kind: Option<String> = tx
            .query_row(
                "SELECT kind FROM tasks WHERE id = ? AND person = ?",
                params![task.to_string(), person],
                |row| row.get(0),
            )
            .optional()
            .map_err(|source| self.db_error(source))?;
        match kind.as_deref() {
            Some("upload") => {}
            Some(_) => {
                return Err(MediaStoreError::TaskNotUpload {
                    path: self.path.clone(),
                    task,
                });
            }
            None => {
                return Err(MediaStoreError::TaskNotFound {
                    path: self.path.clone(),
                    task,
                });
            }
        }
        let start: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position) + 1, 0) FROM task_items
                 WHERE person = ? AND task_id = ?",
                params![person, task.to_string()],
                |row| row.get(0),
            )
            .map_err(|source| self.db_error(source))?;
        self.insert_items(&tx, person, task, items, start)?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(())
    }

    /// 任务里每一项的已收字节，按加入顺序。
    pub fn item_offsets(
        &self,
        person: &str,
        task: TaskId,
    ) -> Result<Vec<(String, u64)>, MediaStoreError> {
        let conn = self.conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT item_id, upload_offset FROM task_items
                 WHERE person = ? AND task_id = ? ORDER BY position, item_id",
            )
            .map_err(|source| self.db_error(source))?;
        let rows = stmt
            .query_map(params![person, task.to_string()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
            })
            .map_err(|source| self.db_error(source))?;
        rows.collect::<Result<_, _>>()
            .map_err(|source| self.db_error(source))
    }

    /// 回写一项的偏移与状态；返回是否落到了这个人的行上。
    pub fn save_item(
        &self,
        person: &str,
        task: TaskId,
        item: &UploadItem,
    ) -> Result<bool, MediaStoreError> {
        let conn = self.conn()?;
        let changed = conn
            .execute(
                "UPDATE task_items SET path = ?, size = ?, checksum = ?, taken_at = ?, state = ?,
                                       upload_offset = ?
                 WHERE person = ? AND task_id = ? AND item_id = ?",
                params![
                    item.path,
                    item.size,
                    item.checksum,
                    item.taken_at,
                    self.json("state", &item.state)?,
                    item.upload_offset,
                    person,
                    task.to_string(),
                    item.item_id,
                ],
            )
            .map_err(|source| self.db_error(source))?;
        Ok(changed > 0)
    }

    pub(super) fn insert_items(
        &self,
        conn: &Connection,
        person: &str,
        task: TaskId,
        items: &[UploadItem],
        start: i64,
    ) -> Result<(), MediaStoreError> {
        let mut stmt = conn
            .prepare(
                "INSERT INTO task_items (person, task_id, item_id, position, path, size, checksum,
                                         taken_at, state, upload_offset)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .map_err(|source| self.db_error(source))?;
        for (offset, item) in items.iter().enumerate() {
            stmt.execute(params![
                person,
                task.to_string(),
                item.item_id,
                start + offset as i64,
                item.path,
                item.size,
                item.checksum,
                item.taken_at,
                self.json("state", &item.state)?,
                item.upload_offset,
            ])
            .map_err(|source| self.db_error(source))?;
        }
        Ok(())
    }

    pub(super) fn items(
        &self,
        conn: &Connection,
        person: &str,
        task: &str,
    ) -> Result<Vec<UploadItem>, MediaStoreError> {
        let mut stmt = conn
            .prepare(
                "SELECT item_id, path, size, checksum, taken_at, state, upload_offset
                 FROM task_items WHERE person = ? AND task_id = ? ORDER BY position, item_id",
            )
            .map_err(|source| self.db_error(source))?;
        let rows = stmt
            .query_map(params![person, task], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)? as u64,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)? as u64,
                ))
            })
            .map_err(|source| self.db_error(source))?;
        rows.map(|row| {
            let (item_id, path, size, checksum, taken_at, state, upload_offset) =
                row.map_err(|source| self.db_error(source))?;
            Ok(UploadItem {
                item_id,
                path,
                size,
                checksum,
                taken_at: taken_at.map(|value| value as u64),
                state: self.read_json("state", &state)?,
                upload_offset,
            })
        })
        .collect()
    }
}
