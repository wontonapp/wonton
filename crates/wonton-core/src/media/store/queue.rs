//! 每人的播放队列：整条读写，按版本比较写。

use rusqlite::{Connection, OptionalExtension, params};
use wonton_protocol::media::Queue;

use super::MediaStoreError;
use super::Store;
use super::schema::{QueueRow, queue_row};

impl Store {
    pub fn queue(&self, person: &str) -> Result<Option<Queue>, MediaStoreError> {
        let conn = self.conn()?;
        let row: Option<QueueRow> = conn
            .query_row(
                "SELECT revision, entries, cursor, mode, sleep_at_ms FROM queue WHERE person = ?",
                params![person],
                queue_row,
            )
            .optional()
            .map_err(|source| self.db_error(source))?;
        row.map(|row| {
            Ok(Queue {
                revision: row.revision as u64,
                entries: self.read_json("entries", &row.entries)?,
                cursor: row.cursor.map(|value| value as usize),
                mode: self.read_json("mode", &row.mode)?,
                sleep_at_ms: row.sleep_at_ms.map(|value| value as u64),
            })
        })
        .transpose()
    }

    pub fn save_queue(&self, person: &str, queue: &Queue) -> Result<(), MediaStoreError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO queue (person, revision, entries, cursor, mode, sleep_at_ms)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(person) DO UPDATE SET
                 revision = excluded.revision, entries = excluded.entries, cursor = excluded.cursor,
                 mode = excluded.mode, sleep_at_ms = excluded.sleep_at_ms",
            params![
                person,
                queue.revision,
                self.json("entries", &queue.entries)?,
                queue.cursor.map(|value| value as i64),
                self.json("mode", &queue.mode)?,
                queue.sleep_at_ms,
            ],
        )
        .map_err(|source| self.db_error(source))?;
        Ok(())
    }

    /// 只在库里的版本还是 `expected` 时写（没有行算第 0 版）；写上了回真，别处先改了回假。
    pub fn save_queue_cas(
        &self,
        person: &str,
        queue: &Queue,
        expected: u64,
    ) -> Result<bool, MediaStoreError> {
        let conn = self.conn()?;
        self.queue_cas(&conn, person, queue, expected)
    }

    pub(super) fn queue_cas(
        &self,
        conn: &Connection,
        person: &str,
        queue: &Queue,
        expected: u64,
    ) -> Result<bool, MediaStoreError> {
        let changed = conn
            .execute(
                "INSERT INTO queue (person, revision, entries, cursor, mode, sleep_at_ms)
                 VALUES (?, ?, ?, ?, ?, ?)
                 ON CONFLICT(person) DO UPDATE SET
                     revision = excluded.revision, entries = excluded.entries,
                     cursor = excluded.cursor, mode = excluded.mode,
                     sleep_at_ms = excluded.sleep_at_ms
                 WHERE queue.revision = ?",
                params![
                    person,
                    queue.revision,
                    self.json("entries", &queue.entries)?,
                    queue.cursor.map(|value| value as i64),
                    self.json("mode", &queue.mode)?,
                    queue.sleep_at_ms,
                    expected,
                ],
            )
            .map_err(|source| self.db_error(source))?;
        Ok(changed == 1)
    }
}
