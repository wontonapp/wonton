use std::sync::Arc;

use axum::extract::{Extension, Request, State};
use axum::response::Response;
use hyper::StatusCode;
use wonton_protocol::{FileFailure, FileId};

use super::super::super::api::languages;
use super::super::{Caller, respond};
use super::{check_tus, forward, header_u64};
use crate::files::uploads::UploadState;
use crate::files::{Failure, Files, new_upload_id};
use crate::gateway::Gateway;
use crate::l10n;
use crate::plugin::languages::Languages;

/// 客户端还没拿到编号的上传。它接不上也取消不了，部分数据不留着占盘 24 小时、让重传报 `storage_full`。请求断了 handler 会被丢掉，所以
/// 没说要留下就在单独的任务里作废。
struct Unclaimed {
    files: Arc<Files>,
    id: FileId,
    settled: bool,
}

impl Unclaimed {
    fn new(files: &Arc<Files>, id: &FileId) -> Self {
        Self {
            files: files.clone(),
            id: id.clone(),
            settled: false,
        }
    }

    fn spawn_abandon(&mut self) -> tokio::task::JoinHandle<()> {
        self.settled = true;
        let (files, id) = (self.files.clone(), self.id.clone());
        tokio::spawn(async move {
            let turn = files.upload_turn(&id).await;
            files.upload_unclaimed(&turn).await;
        })
    }

    /// 客户端拿不到编号了，做完再回答。
    async fn abandon(mut self) {
        if let Err(e) = self.spawn_abandon().await {
            tracing::warn!(file = %self.id, error = %e, "作废上传的任务中止");
        }
    }

    fn keep(mut self) {
        self.settled = true;
    }
}

impl Drop for Unclaimed {
    fn drop(&mut self) {
        if !self.settled {
            drop(self.spawn_abandon());
        }
    }
}

pub(super) async fn create(
    State(gateway): State<Arc<Gateway>>,
    Extension(caller): Extension<Caller>,
    req: Request,
) -> Response {
    let langs = languages(req.headers());
    respond(create_upload(&gateway, &caller, req, &langs).await)
}

async fn create_upload(
    gateway: &Gateway,
    caller: &Caller,
    req: Request,
    langs: &Languages,
) -> Result<Response, Failure> {
    check_tus(&req, langs)?;
    let id = new_upload_id();
    let unclaimed = Unclaimed::new(&caller.files, &id);
    let response = match forward(gateway, caller, req, Some(&id), langs).await {
        Ok(response) => response,
        Err(e) => {
            unclaimed.abandon().await;
            return Err(e);
        }
    };
    let created = response
        .headers()
        .get(hyper::header::LOCATION)
        .and_then(|location| location.to_str().ok())
        .and_then(|location| location.rsplit('/').next())
        .and_then(|id| id.parse::<FileId>().ok());
    // tusd 等钩子超时也回 500（见 `Files::upload_being_created`）。要在作废之前看：作废排在钩子后面，钩子做完的一小会儿里也还认
    // （见 `creating` 的 `DONE_GRACE`），写完得比 tusd 的期限早一点点也一样判得出是核心自己慢。
    let slow = response.status() == StatusCode::INTERNAL_SERVER_ERROR
        && caller.files.upload_being_created(&id);
    if slow {
        tracing::warn!(file = %id, "tusd 等不及核心建上传（pre-create 钩子超时），回忙");
        // 不等作废：它排在卡住的钩子后面。客户端拿不到这个编号，先回答；放下 `unclaimed` 时在后台作废。
        drop(unclaimed);
        return Err(Failure::new(
            FileFailure::ServiceUnavailable,
            l10n::text(langs, "files-upload-hook-slow", &[]),
        ));
    }
    // 创建时就带了字节，写的时候磁盘满了。按还差多少算，不是声明的长度：写了大半以后网络断了引起的 500 不是磁盘的事。
    let full = if response.status() == StatusCode::INTERNAL_SERVER_ERROR {
        caller.files.upload_out_of_space(&id, langs).await
    } else {
        None
    };
    if full.is_some() || created.is_none() {
        unclaimed.abandon().await;
    } else {
        unclaimed.keep();
    }
    if let Some(full) = full {
        return Err(full);
    }
    if response.status() == StatusCode::CREATED
        && let Some(id) = created
    {
        // 空文件，或者创建时就带上了全部字节：不会再有 PATCH。上传已经创建了，这里失败也照样回 tusd 的响应：客户端要靠
        // `Location` 问进度，问的时候会再放一次。
        let offset = header_u64(&response, super::UPLOAD_OFFSET).unwrap_or(0);
        if let Err(e) = finish_if_complete(caller, &id, offset, langs).await {
            tracing::error!(file = %id, error = %e, "放创建时就传完的文件失败，客户端问进度时再试");
        }
    }
    Ok(response)
}

async fn finish_if_complete(
    caller: &Caller,
    id: &FileId,
    offset: u64,
    langs: &Languages,
) -> Result<(), Failure> {
    if let UploadState::Pending { size, .. } = caller.files.upload_state(id).await?
        && offset == size
    {
        caller.files.finish_upload(id, langs).await?;
    }
    Ok(())
}
