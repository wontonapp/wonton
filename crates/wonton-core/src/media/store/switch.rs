//! 会话和队列、提供方放在一个事务里的比较写。
//!
//! 分开写的话，中间插进来的队列改动会被这次整条写回盖掉，所以这些写要把版本都验过再一起落。

use rusqlite::params;
use wonton_protocol::media::{PlaybackSession, Queue};

use super::MediaStoreError;
use super::Store;

impl Store {
    /// 换曲：会话和队列指针一起写，两边都还是读到的那一版才写，否则都不写。
    pub fn save_session_and_queue_cas(
        &self,
        session: &PlaybackSession,
        expected_version: u64,
        queue: &Queue,
        expected_revision: u64,
    ) -> Result<bool, MediaStoreError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        if !self.queue_cas(&tx, &session.person, queue, expected_revision)?
            || !self.session_cas(&tx, session, expected_version)?
        {
            return Ok(false);
        }
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(true)
    }

    /// 换了提供方的新计划：会话和它记的提供方一起写，计划和提供方不会各是各家的。
    pub fn save_session_cas_on(
        &self,
        session: &PlaybackSession,
        expected_version: u64,
        provider: &str,
    ) -> Result<bool, MediaStoreError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        if !self.session_cas(&tx, session, expected_version)? {
            return Ok(false);
        }
        tx.execute(
            "UPDATE sessions SET provider = ? WHERE id = ?",
            params![provider, session.id.to_string()],
        )
        .map_err(|source| self.db_error(source))?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(true)
    }

    /// 换曲落定：会话（带新计划）、队列指针、会话记的提供方一起写，两边都还是读到的那一版才写，否则都不写。
    pub fn save_step_cas(
        &self,
        session: &PlaybackSession,
        expected_version: u64,
        queue: &Queue,
        expected_revision: u64,
        provider: &str,
    ) -> Result<bool, MediaStoreError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        if !self.queue_cas(&tx, &session.person, queue, expected_revision)?
            || !self.session_cas(&tx, session, expected_version)?
        {
            return Ok(false);
        }
        tx.execute(
            "UPDATE sessions SET provider = ? WHERE id = ?",
            params![provider, session.id.to_string()],
        )
        .map_err(|source| self.db_error(source))?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(true)
    }
}
