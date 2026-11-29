use std::fs;

use super::super::manifest::PluginId;
use super::record::read_record;
use super::{InstalledRecord, RecordFile, Store, StoreError, remove_file, write_json};

impl Store {
    /// 读出全部记录，按 ID 排序。单个记录读不出、已损坏或与文件名不符只体现在它自己的结果里；
    /// 只有记录目录本身读不了才返回错误。文件名不是插件 ID 的文件不是核心写的，记日志后跳过。
    pub fn load_all(&self) -> Result<Vec<RecordFile>, StoreError> {
        let io = |source| StoreError::Io {
            path: self.dir.clone(),
            source,
        };
        let mut files = Vec::new();
        for entry in fs::read_dir(&self.dir).map_err(io)? {
            let path = entry.map_err(io)?.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let id = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| PluginId::parse(stem).ok());
            let Some(id) = id else {
                tracing::warn!(path = %path.display(), "插件记录目录里有无法识别的文件，已跳过");
                continue;
            };
            let record = read_record(&path, &id, &self.owner_langs());
            files.push(RecordFile { id, record });
        }
        files.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(files)
    }

    /// 一个插件的记录；没有时为 `None`。
    pub fn load(&self, id: &PluginId) -> Result<Option<InstalledRecord>, StoreError> {
        let path = self.path(id);
        if !path.exists() {
            return Ok(None);
        }
        read_record(&path, id, &self.owner_langs()).map(Some)
    }

    pub fn save(&self, record: &InstalledRecord) -> Result<(), StoreError> {
        let _writing = self.writes.lock().expect("插件记录写锁中毒");
        write_json(&self.path(&record.id), record)
    }

    /// 普通设置与回滚只提交元数据，不能覆盖独立保存的生命周期或客户端入口状态。
    pub(in crate::plugin) fn save_metadata(
        &self,
        record: &InstalledRecord,
    ) -> Result<(), StoreError> {
        let _writing = self.writes.lock().expect("插件记录写锁中毒");
        let path = self.path(&record.id);
        let mut updated = record.clone();
        if let Some(current) = self.load(&record.id)? {
            updated.lifecycle = current.lifecycle;
            updated.entry_label = current.entry_label;
            updated.clients_entries = current.clients_entries;
            updated.setup_done_ever = current.setup_done_ever;
        }
        write_json(&path, &updated)
    }

    pub(in crate::plugin) fn save_lifecycle(
        &self,
        id: &PluginId,
        lifecycle: wonton_protocol::PluginLifecycle,
    ) -> Result<(), StoreError> {
        let _writing = self.writes.lock().expect("插件记录写锁中毒");
        let path = self.path(id);
        let mut record = self.load(id)?.ok_or_else(|| StoreError::Io {
            path: path.clone(),
            source: std::io::Error::from(std::io::ErrorKind::NotFound),
        })?;
        record.lifecycle = lifecycle;
        write_json(&path, &record)
    }

    pub fn remove(&self, id: &PluginId) -> Result<(), StoreError> {
        remove_file(&self.path(id))
    }
}
