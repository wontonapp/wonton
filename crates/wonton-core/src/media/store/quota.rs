//! 配额账的查、记、扣与设备上报。
//!
//! 上传按提供方、离线按设备分别记；记之前先查上限，超了整笔记不动。

use rusqlite::{Connection, OptionalExtension, params};
use wonton_protocol::media::view::{QuotaEntry, QuotaView};

use super::MediaStoreError;
use super::Store;
use super::ledger::Ledger;

impl Store {
    /// 两本账的用量与上限，上传跨提供方、离线跨设备各自合计；没记过账的人是两项零，不建行。
    pub fn quota(&self, person: &str) -> Result<QuotaView, MediaStoreError> {
        let conn = self.conn()?;
        self.read_quota(&conn, person)
    }

    /// 记用量，超上限就整笔记不动。上传按提供方、离线按设备分开记；返回记完的合计。
    pub fn add_quota(
        &self,
        person: &str,
        ledger: Ledger,
        provider: Option<&str>,
        device: Option<&str>,
        bytes: u64,
    ) -> Result<QuotaView, MediaStoreError> {
        let (provider, device) = ledger.keys(provider, device)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        let (used, limit) = self
            .ledger_usage(&tx, person, ledger, provider, device)?
            .unwrap_or((0, ledger.default_limit()));
        let want_total = ledger.after(used, limit, bytes)?;
        self.record_usage(&tx, person, ledger, provider, device, want_total, limit)?;
        let view = self.read_quota(&tx, person)?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(view)
    }

    /// 这一格还放不放得下 `bytes`，只看不记；放不下回 [`MediaStoreError::QuotaExceeded`]。
    pub fn check_quota(
        &self,
        person: &str,
        ledger: Ledger,
        provider: Option<&str>,
        device: Option<&str>,
        bytes: u64,
    ) -> Result<(), MediaStoreError> {
        let (provider, device) = ledger.keys(provider, device)?;
        let conn = self.conn()?;
        let (used, limit) = self
            .ledger_usage(&conn, person, ledger, provider, device)?
            .unwrap_or((0, ledger.default_limit()));
        ledger.after(used, limit, bytes).map(|_| ())
    }

    /// 记一笔已经落地的用量（上传入库了、下载写完了），不看上限：放不放得下在任务进 `Preparing` 时查过，
    /// 字节已经在那边了，账要如实记，超了就让下一个任务被拒。
    pub fn charge_quota(
        &self,
        person: &str,
        ledger: Ledger,
        provider: Option<&str>,
        device: Option<&str>,
        bytes: u64,
    ) -> Result<QuotaView, MediaStoreError> {
        let (provider, device) = ledger.keys(provider, device)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        let (used, limit) = self
            .ledger_usage(&tx, person, ledger, provider, device)?
            .unwrap_or((0, ledger.default_limit()));
        let total = used.saturating_add(bytes);
        self.record_usage(&tx, person, ledger, provider, device, total, limit)?;
        let view = self.read_quota(&tx, person)?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(view)
    }

    /// 释放用量，最多减到 0。返回减完的合计。这一格没记过账就不建行，视图的上限才不会多出默认值。
    pub fn take_quota(
        &self,
        person: &str,
        ledger: Ledger,
        provider: Option<&str>,
        device: Option<&str>,
        bytes: u64,
    ) -> Result<QuotaView, MediaStoreError> {
        let (provider, device) = ledger.keys(provider, device)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        if let Some((used, limit)) = self.ledger_usage(&tx, person, ledger, provider, device)? {
            let remaining = used.saturating_sub(bytes);
            self.record_usage(&tx, person, ledger, provider, device, remaining, limit)?;
        }
        let view = self.read_quota(&tx, person)?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(view)
    }

    /// 设备报的离线占用：这台设备那份记成 `bytes`，上限照旧，别的设备那份不动；回记完的合计。设备被移除、
    /// 这个人退出家庭时记成 0。
    pub fn report_offline(
        &self,
        person: &str,
        device: &str,
        bytes: u64,
    ) -> Result<QuotaView, MediaStoreError> {
        let ledger = Ledger::DeviceOffline;
        let (provider, device) = ledger.keys(None, Some(device))?;
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(|source| self.db_error(source))?;
        let limit = self
            .ledger_usage(&tx, person, ledger, provider, device)?
            .map_or(ledger.default_limit(), |(_, limit)| limit);
        self.record_usage(&tx, person, ledger, provider, device, bytes, limit)?;
        let view = self.read_quota(&tx, person)?;
        tx.commit().map_err(|source| self.db_error(source))?;
        Ok(view)
    }

    /// 写一格账。
    #[allow(clippy::too_many_arguments)] // 一格账就是这几个字段，再包结构体只是把参数搬个家。
    fn record_usage(
        &self,
        tx: &rusqlite::Transaction<'_>,
        person: &str,
        ledger: Ledger,
        provider: &str,
        device: &str,
        used: u64,
        limit: Option<u64>,
    ) -> Result<(), MediaStoreError> {
        tx.execute(
            "INSERT INTO quota (person, ledger, provider, device, used, cap)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(person, ledger, provider, device) DO UPDATE SET used = excluded.used",
            params![
                person,
                ledger.as_str(),
                provider,
                device,
                used as i64,
                limit.map(|value| value as i64),
            ],
        )
        .map_err(|source| self.db_error(source))?;
        Ok(())
    }

    /// 这一格的用量与上限；没记过账返回 `None`。
    fn ledger_usage(
        &self,
        conn: &Connection,
        person: &str,
        ledger: Ledger,
        provider: &str,
        device: &str,
    ) -> Result<Option<(u64, Option<u64>)>, MediaStoreError> {
        self.quota_row(conn, person, ledger, provider, device)
    }

    fn quota_row(
        &self,
        conn: &Connection,
        person: &str,
        ledger: Ledger,
        provider: &str,
        device: &str,
    ) -> Result<Option<(u64, Option<u64>)>, MediaStoreError> {
        let row: Option<(i64, Option<i64>)> = conn
            .query_row(
                "SELECT used, cap FROM quota
                 WHERE person = ? AND ledger = ? AND provider = ? AND device = ?",
                params![person, ledger.as_str(), provider, device],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|source| self.db_error(source))?;
        Ok(row.map(|(used, limit)| (used as u64, limit.map(|value| value as u64))))
    }

    fn read_quota(&self, conn: &Connection, person: &str) -> Result<QuotaView, MediaStoreError> {
        let mut stmt = conn
            .prepare("SELECT ledger, used, cap FROM quota WHERE person = ?")
            .map_err(|source| self.db_error(source))?;
        let rows = stmt
            .query_map(params![person], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)? as u64,
                    row.get::<_, Option<i64>>(2)?,
                ))
            })
            .map_err(|source| self.db_error(source))?;
        let mut upload = QuotaEntry {
            used: 0,
            limit: Ledger::ProviderUpload.default_limit(),
        };
        let mut offline = QuotaEntry {
            used: 0,
            limit: None,
        };
        let mut saw_upload = false;
        let mut saw_offline = false;
        for row in rows {
            let (ledger, used, limit) = row.map_err(|source| self.db_error(source))?;
            match ledger.as_str() {
                "provider_upload" => {
                    upload.used = upload.used.saturating_add(used);
                    upload.limit = add_cap(saw_upload, upload.limit, limit);
                    saw_upload = true;
                }
                "device_offline" => {
                    offline.used = offline.used.saturating_add(used);
                    offline.limit = add_cap(saw_offline, offline.limit, limit);
                    saw_offline = true;
                }
                _ => {}
            }
        }
        Ok(QuotaView {
            provider_upload: upload,
            device_offline: offline,
        })
    }
}

/// 合计上限：第一行取它的值，之后都有限才相加，出现不限就整体不限。
fn add_cap(seen: bool, sum: Option<u64>, cap: Option<i64>) -> Option<u64> {
    match (seen, sum, cap) {
        (false, _, cap) => cap.map(|value| value as u64),
        (true, Some(sum), Some(cap)) => Some(sum.saturating_add(cap as u64)),
        _ => None,
    }
}
