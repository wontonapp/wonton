//! 取消、丢掉记录和删除本机上的下载文件。

use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::{CoreError, FileId, TransferState};

use super::FilesLink;
use super::api::Api;
use super::download;
use super::store::Job;
use super::upload;
use super::util::invalid;
use crate::l10n::{CATALOG, language};

impl FilesLink {
    /// 取消和传完撞上时不算错：已经做完或失败的不动。字节传完后只是不发链接了：tus 不再认这个编号，文件留在服务器上，由核心到期清掉
    /// （ADR-0020）。
    pub(super) fn cancel(self: &Arc<Self>, id: &str) -> Result<(), CoreError> {
        let Some(record) = self.store.get(id) else {
            return Err(invalid(&l10n!(
                CATALOG,
                language(),
                "files-transfer-not-found"
            )));
        };
        if !matches!(
            record.state,
            TransferState::Running | TransferState::Paused | TransferState::LinkNotSent { .. }
        ) {
            return Ok(());
        }
        self.stop_worker(id);
        let Some(record) = self.store.remove(id) else {
            return Ok(());
        };
        match (record.job, record.file) {
            (Job::Upload { uploaded: true, .. }, _) => {}
            (Job::Upload { .. }, Some(file)) => {
                if let Ok(api) = Api::connect(&self.home) {
                    self.runtime.spawn(upload::abort(api, file));
                }
            }
            (Job::Upload { .. }, None) => {}
            // 下载的东西都在 downloads/<编号>/ 里：半截的、改名前留下的，连目录一起删。
            (Job::Download { .. }, Some(file)) => {
                if let Err(error) = self.remove_download_dir(&file) {
                    tracing::info!(error = %error, "could not remove the download folder");
                }
            }
            (Job::Download { .. }, None) => {}
        }
        Ok(())
    }

    pub(super) fn dismiss(&self, id: &str, delete_local_file: bool) -> Result<(), CoreError> {
        let Some(record) = self.store.get(id) else {
            return Err(invalid(&l10n!(
                CATALOG,
                language(),
                "files-transfer-not-found"
            )));
        };
        if matches!(record.state, TransferState::Running | TransferState::Paused) {
            return Err(invalid(&l10n!(
                CATALOG,
                language(),
                "files-dismiss-transfer-running"
            )));
        }
        match &record.job {
            Job::Upload { .. } if delete_local_file => {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "files-dismiss-upload-source-protected"
                )));
            }
            Job::Upload { .. } => {}
            // 带删除的清理连目录一起删：里面可能有改名前留下的、没人认领的文件。
            Job::Download { .. } if delete_local_file => {
                if let Some(file) = &record.file {
                    self.remove_download_dir(file)?;
                }
            }
            // 只清记录：文件留着，半截的删掉。
            Job::Download { path, .. } => self.remove_part(path.as_deref()),
        }
        self.store.remove(id);
        Ok(())
    }

    /// 下载的东西都放在 `downloads/<编号>/` 里：半截的、做完的、改名前留下的。连目录一起删，里面不留没人认领的
    /// 文件。删不掉时如实报错：接着下会把旧内容和新拼在一起。删不掉也不要紧的调用方自己记日志。
    /// 该是目录的地方是别人放的一个文件时不算我们的没删掉：里面没有我们的东西，下载接着走，建目录时如实报错。
    pub(super) fn remove_download_dir(&self, id: &FileId) -> Result<(), CoreError> {
        let dir = self.downloads_dir.join(id.as_str());
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotADirectory => {}
            Err(e) => {
                return Err(CoreError::Storage {
                    reason: l10n!(
                        CATALOG,
                        language(),
                        "files-delete-local-failed",
                        reason = e.to_string()
                    ),
                });
            }
        }
        Ok(())
    }

    fn remove_part(&self, path: Option<&str>) {
        let Some(path) = path else {
            return;
        };
        let part = download::part_path(&self.downloads_dir.join(path));
        self.runtime.spawn(async move {
            if let Err(e) = tokio::fs::remove_file(&part).await
                && e.kind() != std::io::ErrorKind::NotFound
            {
                tracing::info!(error = %e, "could not remove the partial download file");
            }
        });
    }
}
