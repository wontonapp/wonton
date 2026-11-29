//! 传输的工作任务：同一编号只跑一个，收尾时写终态，有进展才断的很快再试。

use std::sync::Arc;
use std::time::Duration;

use wonton_l10n::l10n;
use wonton_protocol::{FileFailure, TransferState};

use super::FilesLink;
use super::api::Problem;
use super::download;
use super::store::{Job, Record};
use super::upload;
use super::util::lock;
use crate::l10n::{CATALOG, language};

/// 这次传动了一些才断的话很快再试：多半只是这条连接断了。一点没动的等 [`super::follow_home::RETRY`]，不然核心一直不回答时会不停地重试。
const RETRY_SOON: Duration = Duration::from_secs(3);

impl FilesLink {
    /// 暂停的都接着传。
    pub(super) fn resume(self: &Arc<Self>) {
        for id in self.store.paused() {
            self.spawn_worker(&id);
        }
    }

    pub(super) fn spawn_worker(self: &Arc<Self>, id: &str) {
        let mut workers = lock(&self.workers);
        if workers.contains_key(id) {
            return;
        }
        // 登记和接手是一步（同一把锁），收尾的 worker 把终态写进同一个锁才注销：撞上收尾的接手在锁外等一拍，
        // 接手时状态已经落定，不会吞掉一拍重发或恢复。不看原状态就改成进行中的话，两次撞上会把做完的改回去
        // 再跑一遍（带房间的上传多发一条链接）。
        let Some(record) = self.store.update(id, |record| {
            if matches!(
                record.state,
                TransferState::Running | TransferState::Paused | TransferState::LinkNotSent { .. }
            ) {
                record.state = TransferState::Running;
                record.paused_because = None;
            }
        }) else {
            return;
        };
        if !matches!(record.state, TransferState::Running) {
            return;
        }
        let (link, owned) = (self.clone(), id.to_owned());
        let worker = self.runtime.spawn(async move {
            let Some((outcome, started_at)) = link.work(&owned).await else {
                lock(&link.workers).remove(&owned);
                return;
            };
            // 终态的写入和注销是一步（同一把锁）：重发、恢复撞上收尾时，在锁外等一拍，接手时状态已经落定，
            // 不会有一拍被吞掉、也不会接手到还没写完的中间状态。
            let mut workers = lock(&link.workers);
            let updated = link.store.update(&owned, |record| {
                record.state = match outcome {
                    Ok(()) => TransferState::Done,
                    Err(Problem::Interrupted(message)) => {
                        tracing::info!(transfer = %record.id, %message, "transfer interrupted; it will resume once connected");
                        TransferState::Paused
                    }
                    Err(Problem::ServicesDown(message)) => {
                        record.paused_because = Some(message);
                        TransferState::Paused
                    }
                    Err(Problem::Failed(reason, message)) => TransferState::Failed { reason, message },
                    Err(Problem::LinkNotSent(reason, message)) => {
                        TransferState::LinkNotSent { reason, message }
                    }
                };
            });
            workers.remove(&owned);
            if updated.is_some_and(|record| {
                record.state == TransferState::Paused && record.transferred_bytes > started_at
            }) {
                drop(workers);
                let kick = link.clone();
                link.runtime.spawn(async move {
                    tokio::time::sleep(RETRY_SOON).await;
                    kick.foregrounded();
                });
            }
        });
        workers.insert(id.to_owned(), worker);
    }

    async fn work(self: &Arc<Self>, id: &str) -> Option<(Result<(), Problem>, u64)> {
        // 接手时状态已经是进行中了（spawn_worker 在登记的同时改写），这里只读。
        let record = self.store.get(id)?;
        let started_at = record.transferred_bytes;
        let current = self.home.view().server_id;
        let outcome = if current.as_deref() == Some(record.server.as_str()) {
            self.transfer(record).await
        } else {
            Err(Problem::Failed(
                FileFailure::FileUnknown,
                l10n!(CATALOG, language(), "files-transfer-server-changed"),
            ))
        };
        Some((outcome, started_at))
    }

    async fn transfer(self: &Arc<Self>, record: Record) -> Result<(), Problem> {
        let queue = match record.job {
            Job::Upload { .. } => &self.uploads,
            Job::Download { .. } => &self.downloads,
        };
        let _turn = queue
            .clone()
            .acquire_owned()
            .await
            .expect("the semaphore is never closed");
        match record.job {
            Job::Upload { .. } => upload::run(self, record).await,
            Job::Download { .. } => download::run(self, record).await,
        }
    }

    pub(super) fn stop_worker(&self, id: &str) {
        if let Some(worker) = lock(&self.workers).remove(id) {
            worker.abort();
        }
    }
}
