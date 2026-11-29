//! 开始一次传输：上传、下载都先写一条记录再交给队列；链接没发出的重发也在这儿。

use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::{CoreError, FileId, TransferDirection, TransferState, UploadSource};

use super::FilesLink;
use super::store::{Job, Record};
use super::util::{invalid, local_id, lock};
use crate::l10n::{CATALOG, language};

impl FilesLink {
    fn current_server(&self) -> Result<String, CoreError> {
        self.home
            .view()
            .server_id
            .ok_or_else(|| CoreError::NotReady {
                reason: l10n!(CATALOG, language(), "files-api-not-connected"),
            })
    }

    pub(super) fn start_upload(
        self: &Arc<Self>,
        source: UploadSource,
        name: String,
        mime_type: Option<String>,
        room: Option<String>,
    ) -> Result<(), CoreError> {
        let room = room.filter(|room| !room.is_empty());
        let record = self.upload_record(source, name, mime_type, room)?;
        self.start(record)
    }

    pub(super) fn upload_record(
        &self,
        source: UploadSource,
        name: String,
        mime_type: Option<String>,
        room: Option<String>,
    ) -> Result<Record, CoreError> {
        if name.trim().is_empty() {
            return Err(invalid(&l10n!(CATALOG, language(), "files-name-required")));
        }
        Ok(Record {
            id: local_id(),
            server: self.current_server()?,
            name,
            file: None,
            source: None,
            transferred_bytes: 0,
            total_bytes: None,
            state: TransferState::Running,
            paused_because: None,
            job: Job::Upload {
                source,
                mime_type,
                room,
                stamp: None,
                uploaded: false,
            },
        })
    }

    pub(super) fn start_download(
        self: &Arc<Self>,
        id: FileId,
        room: String,
    ) -> Result<(), CoreError> {
        let same_file: Vec<_> = self
            .store
            .view()
            .all()
            .filter(|transfer| {
                transfer.direction == TransferDirection::Download
                    && transfer.file.as_ref() == Some(&id)
            })
            .cloned()
            .collect();
        let writing = same_file.iter().any(|transfer| {
            matches!(
                transfer.state,
                TransferState::Running | TransferState::Paused
            )
        });
        if writing {
            return Err(invalid(&l10n!(
                CATALOG,
                language(),
                "files-download-already-running"
            )));
        }
        let server = self.current_server()?;
        // 重下一次：之前那条做完或失败的说的已经不是这次了，留着的话不知道该看哪条。
        for old in same_file {
            self.store.remove(&old.id);
        }
        // 旧名字的文件没有入口（服务器上的文件改过名），里面没人认领的东西一起清掉；半截的也从头来。
        self.remove_download_dir(&id)?;
        lock(&self.stale).remove(&id);
        lock(&self.checked).remove(&id);
        // 名字问到之前先用卡片上的，卡片没取过就显示编号。
        let cached = lock(&self.cards).get(&id).map(|(_, info)| info.clone());
        let name = cached
            .as_ref()
            .map_or_else(|| id.to_string(), |info| info.name.clone());
        self.start(Record {
            id: local_id(),
            server,
            name,
            file: Some(id),
            source: cached.map(|info| info.source),
            transferred_bytes: 0,
            total_bytes: None,
            state: TransferState::Running,
            paused_because: None,
            job: Job::Download {
                path: None,
                etag: None,
                room: Some(room),
            },
        })
    }

    /// 只重发链接。不欠链接时什么都不做：连点两下第二下不算错（壳不弹窗），也不重跑一遍；做完的、失败的
    /// 更不该再跑，带房间的上传会多发一条链接。
    pub(super) fn resend_link(self: &Arc<Self>, id: &str) -> Result<(), CoreError> {
        if self.store.get(id).is_none() {
            return Err(invalid(&l10n!(
                CATALOG,
                language(),
                "files-transfer-not-found"
            )));
        }
        self.spawn_worker(id);
        Ok(())
    }

    pub(super) fn start(self: &Arc<Self>, record: Record) -> Result<(), CoreError> {
        let id = record.id.clone();
        self.store.insert(record)?;
        self.spawn_worker(&id);
        Ok(())
    }
}
