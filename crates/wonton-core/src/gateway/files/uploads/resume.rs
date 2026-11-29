use std::sync::Arc;

use axum::extract::{Extension, Path, Request, State};
use axum::response::Response;
use hyper::{Method, StatusCode};
use wonton_protocol::FileFailure;

use super::super::super::api::languages;
use super::super::{Caller, failure, parse_id, respond};
use super::{
    already_finished, cancelled_response, check_tus, finished_response, forward, header_u64,
};
use crate::files::uploads::UploadState;
use crate::files::{Failure, device_label};
use crate::gateway::Gateway;
use crate::l10n;
use crate::plugin::languages::Languages;

pub(super) async fn resume(
    State(gateway): State<Arc<Gateway>>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    req: Request,
) -> Response {
    let langs = languages(req.headers());
    // 取消在单独的任务里：请求断了 handler 会被丢掉，这个上传的队也跟着放开，清理或者重试就会和还在跑的作废并发。
    if req.method() == Method::DELETE {
        let langs = langs.clone();
        let cancelling = tokio::spawn(async move {
            respond(resume_upload(&gateway, &caller, &id, req, &langs).await)
        });
        return cancelling.await.unwrap_or_else(|e| {
            failure(&Failure::new(
                FileFailure::Internal,
                format!("取消上传的任务中止：{e}"),
            ))
        });
    }
    respond(resume_upload(&gateway, &caller, &id, req, &langs).await)
}

async fn resume_upload(
    gateway: &Gateway,
    caller: &Caller,
    id: &str,
    req: Request,
    langs: &Languages,
) -> Result<Response, Failure> {
    check_tus(&req, langs)?;
    let id = parse_id(id, langs)?;
    let method = req.method().clone();
    // 取消全程占着这个上传：tusd 删了数据之后，放文件不能再接着放。
    let cancelling = if method == Method::DELETE {
        Some(caller.files.upload_turn(&id).await)
    } else {
        None
    };
    let size = match caller.files.upload_state(&id).await? {
        UploadState::Pending { size, device } => {
            // 没传完的上传只属于创建它的设备：编号被别的设备知道了，也接不上、取消不了。
            if device != device_label(&caller.device) {
                return Err(Failure::new(
                    FileFailure::NotShared,
                    l10n::text(langs, "files-upload-other-device", &[]),
                ));
            }
            // 判定很久没有进度靠这个，见 `Uploads::seen`。放在核对设备之后：别的设备不能续这个上传的命。
            if method != Method::DELETE && !caller.files.upload_seen(&id).await {
                return Err(Failure::new(
                    FileFailure::FileUnknown,
                    l10n::text(langs, "files-upload-stale", &[]),
                ));
            }
            size
        }
        UploadState::Finished { size } => {
            caller.files.authorize(&id, &caller.who, langs).await?;
            return if method == Method::HEAD {
                Ok(finished_response(size))
            } else {
                Err(already_finished(langs, &id))
            };
        }
        UploadState::Unknown => {
            return Err(Failure::new(
                FileFailure::FileUnknown,
                l10n::text(langs, "files-not-found", &[]),
            ));
        }
    };
    let response = forward(gateway, caller, req, None, langs).await?;
    let status = response.status();
    if status == StatusCode::NOT_FOUND {
        let waited;
        let turn = match &cancelling {
            Some(turn) => turn,
            None => {
                waited = caller.files.upload_turn(&id).await;
                &waited
            }
        };
        return match caller.files.settle_lost_upload(turn).await? {
            UploadState::Finished { size } => {
                caller.files.authorize(&id, &caller.who, langs).await?;
                if method == Method::HEAD {
                    Ok(finished_response(size))
                } else {
                    Err(already_finished(langs, &id))
                }
            }
            // 客户端要取消，这个上传已经取消掉了。
            _ if method == Method::DELETE => Ok(cancelled_response()),
            _ => Err(Failure::new(
                FileFailure::FileUnknown,
                l10n::text(langs, "files-tusd-gone", &[]),
            )),
        };
    }
    if method == Method::PATCH
        && status == StatusCode::INTERNAL_SERVER_ERROR
        && let Some(full) = caller.files.upload_out_of_space(&id, langs).await
    {
        return Err(full);
    }
    if let Some(turn) = &cancelling
        && status == StatusCode::NO_CONTENT
    {
        caller.files.upload_cancelled(turn).await;
    }
    // 最后一个 PATCH 回 204 就等于文件可用。上次放失败了，客户端问进度时再放一次，放不了就如实说。
    let answered = (method == Method::PATCH && status == StatusCode::NO_CONTENT)
        || (method == Method::HEAD && status == StatusCode::OK);
    if answered && header_u64(&response, super::UPLOAD_OFFSET) == Some(size) {
        caller.files.finish_upload(&id, langs).await?;
    }
    Ok(response)
}
