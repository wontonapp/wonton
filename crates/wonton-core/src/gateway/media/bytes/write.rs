//! 续写的 `PATCH /tasks/{id}/uploads/{item}`：核对偏移，体和 `Content-Range` 原样转给提供方；
//! 偏移对不上回 409，提供方那边上传过期就原地重开。

use std::sync::Arc;

use axum::Extension;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::response::Response;
use hyper::StatusCode;
use hyper::header::{self, HeaderMap, HeaderName};
use wonton_protocol::media::uploads::UPLOAD_OFFSET_HEADER;
use wonton_protocol::media::{MediaFailureCode, MediaTask};

use super::super::tasks::{own_task, parse_task};
use super::super::{Caller, reply, service_failure};
use super::common::{Reply, pass};
use super::upload::{advance, fail_task, finish, offset, open_upload, upload_item, upload_route};
use crate::gateway::Gateway;
use crate::plugin::media_source::failure;

pub(in crate::gateway::media) async fn upload_write(
    State(gateway): State<Arc<Gateway>>,
    Extension(caller): Extension<Caller>,
    Path((id, item)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let task = match parse_task(&id).and_then(|task| own_task(&caller, task)) {
        Ok(task) => task,
        Err(failure) => return reply(&failure),
    };
    let written = write_upload(&gateway, &caller, &task, &item, &headers, body).await;
    match written {
        Ok((status, at)) => offset(status, at),
        Err(failure) if failure.code == MediaFailureCode::Protocol => reply(&failure),
        Err(failure) => fail_task(&caller, &task, failure),
    }
}

async fn write_upload(
    gateway: &Gateway,
    caller: &Caller,
    task: &MediaTask,
    item: &str,
    headers: &HeaderMap,
    body: Body,
) -> Reply<(StatusCode, u64)> {
    let entry = upload_item(task, item)?;
    let at = resume_at(headers)?;
    let route = upload_route(gateway, caller, task).await?;
    let binding = caller
        .media
        .store
        .upload_binding(&task.person, task.id, item)
        .map_err(|e| service_failure(&e))?
        .filter(|binding| binding.provider == route.provider)
        .ok_or_else(|| {
            failure(
                MediaFailureCode::Protocol,
                "这一项还没开始上传，先 POST 同一个地址",
            )
        })?;
    let patched = route
        .client
        .patch_upload(&task.person, &binding.upload_id, at, pass(headers), body)
        .await;
    let outcome = match patched {
        // 提供方那边这个上传过期了：原地重开一个，回 409 带新偏移，设备照 409 的约定从那里续，任务不失败。
        Err(gone) if gone.code == MediaFailureCode::MediaGone => {
            let reopened = open_upload(caller, &route, task, &entry).await?;
            return Ok((StatusCode::CONFLICT, reopened));
        }
        other => other?,
    };
    advance(caller, task, item, outcome.offset)?;
    if outcome.conflict {
        return Ok((StatusCode::CONFLICT, outcome.offset));
    }
    if outcome.offset >= entry.size {
        finish(caller, &route, task, item, &binding.upload_id).await?;
    }
    Ok((StatusCode::OK, outcome.offset))
}

/// 这一段从哪儿续：`Content-Range` 的起点，没带就看 `Upload-Offset`。
fn resume_at(headers: &HeaderMap) -> Reply<u64> {
    let text = |name: HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
    let from_range = text(header::CONTENT_RANGE).and_then(|value| {
        let spec = value.strip_prefix("bytes")?.trim_start();
        spec.split('-').next()?.trim().parse().ok()
    });
    from_range
        .or_else(|| {
            text(HeaderName::from_static("upload-offset"))?
                .trim()
                .parse()
                .ok()
        })
        .ok_or_else(|| {
            failure(
                MediaFailureCode::Protocol,
                format!("续写要带 Content-Range 或 {UPLOAD_OFFSET_HEADER}"),
            )
        })
}
