//! 文件服务的客户端（ADR-0020）：传输列表、文件卡片、缩略图、给播放器的地址。网络操作都在核心自己的运行时里执行。
//!
//! 传输的结果分四种：做完；中断（[`api::Problem::Interrupted`]、[`api::Problem::ServicesDown`]），状态是暂停，连上、回到前台、过一会儿都会再试；失败，状态里写明原因，
//! 不再试；文件传完了链接没发出，等主人点重发。

mod api;
mod cards;
mod cleanup;
mod download;
mod follow_home;
mod held;
mod link;
mod opener;
mod ops;
mod playback;
mod store;
mod stream;
mod transfers;
mod upload;
mod util;
mod worker;
use wonton_protocol::{
    CoreError, FileAction, FileCard, FileId, FileInfo, FileOperation, HomeStatus,
};

use api::{Api, Problem};
use cards::CARD_TTL;
use std::sync::Arc;
use std::time::Instant;
use util::lock;

pub(crate) use link::FilesLink;
pub use opener::{FileOpenError, FileOpener};

impl FilesLink {
    pub(crate) fn foregrounded(self: &Arc<Self>) {
        if self.home.view().status == HomeStatus::Connected {
            self.resume();
        }
    }

    pub(crate) fn dispatch(self: &Arc<Self>, action: FileAction) -> Result<(), CoreError> {
        match action {
            FileAction::UploadFile {
                source,
                name,
                mime_type,
                room,
            } => self.start_upload(source, name, mime_type, room),
            FileAction::DownloadFile { id, room } => self.start_download(id, room),
            FileAction::CancelTransfer { id } => self.cancel(&id),
            FileAction::DismissTransfer {
                id,
                delete_local_file,
            } => self.dismiss(&id, delete_local_file),
            FileAction::ResendFileLink { id } => self.resend_link(&id),
            FileAction::DeleteFile { id } => {
                lock(&self.cards).remove(&id);
                lock(&self.stale).remove(&id);
                lock(&self.checked).remove(&id);
                self.operate(FileOperation::Delete, id, |api, id| async move {
                    api.delete(&id).await
                });
                Ok(())
            }
            FileAction::SendFileToDevices { id } => {
                self.operate(FileOperation::SendToDevices, id, |api, id| async move {
                    api.send_to_devices(&id).await
                });
                Ok(())
            }
            FileAction::GrantFileToRoom { id, room } => {
                self.operate(FileOperation::GrantToRoom, id, |api, id| async move {
                    api.grant(&id, &room).await
                });
                Ok(())
            }
            FileAction::DismissFileProblem => {
                self.store.set_problem(None);
                Ok(())
            }
        }
    }

    /// 消息下面的文件卡片。做成的缓存一会儿，失败的下次再问。连不上家里的服务器时，手机上有这份文件就照常给：
    /// 打开、分享都用不上网。
    pub(crate) async fn card(&self, id: FileId) -> FileCard {
        // 卡片常被重新取：顺路核对一次手机上这份新不新，最多隔 [`CARD_TTL`] 一轮。
        self.check_local_copy(&id).await;
        if let Some((at, info)) = lock(&self.cards).get(&id)
            && at.elapsed() < CARD_TTL
        {
            return FileCard::Ready { info: info.clone() };
        }
        let failed = |problem: Problem| {
            let (reason, message) = problem.into_parts();
            FileCard::Failed { reason, message }
        };
        match Api::connect(&self.home) {
            Ok(api) => match api.info::<FileInfo>(&id).await {
                Ok(info) => {
                    lock(&self.cards).insert(id, (Instant::now(), info.clone()));
                    FileCard::Ready { info }
                }
                Err(problem) => self.local_card(&id).unwrap_or_else(|| failed(problem)),
            },
            Err(problem) => self.local_card(&id).unwrap_or_else(|| failed(problem)),
        }
    }
}
