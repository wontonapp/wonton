//! `POST /tasks/{id}/uploads/{item}` 和上传的一整套：选提供方、查断点或重开、逐段记偏移、收满就收尾。

use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Json, Response};
use hyper::StatusCode;
use wonton_protocol::media::uploads::{UploadOffset, UploadStart};
use wonton_protocol::media::{
    ItemState, MediaFailure, MediaFailureCode, MediaOperation, MediaTask, TaskTarget, UploadItem,
};

use super::super::tasks::{own_task, parse_task};
use super::super::{Caller, reply, service_failure};
use super::common::Reply;
use crate::gateway::Gateway;
use crate::media::provider::ProviderRoute;
use crate::media::store::UploadBinding;
use crate::plugin::media_source::failure;

pub(super) fn offset(status: StatusCode, upload_offset: u64) -> Response {
    (status, Json(UploadOffset { upload_offset })).into_response()
}

pub(super) fn upload_item(task: &MediaTask, item: &str) -> Reply<UploadItem> {
    let TaskTarget::Upload(items) = &task.target else {
        return Err(failure(MediaFailureCode::Protocol, "这不是上传任务"));
    };
    items
        .iter()
        .find(|entry| entry.item_id == item)
        .cloned()
        .ok_or_else(|| {
            failure(
                MediaFailureCode::MediaGone,
                format!("任务里没有 {item} 这一项"),
            )
        })
}

/// 上传任务记下的提供方；还没记就选一个能上传的记下。
pub(super) async fn upload_route(
    gateway: &Gateway,
    caller: &Caller,
    task: &MediaTask,
) -> Reply<ProviderRoute> {
    let store = &caller.media.store;
    let known = store
        .task_provider(&task.person, task.id)
        .map_err(|e| service_failure(&e))?;
    let providers = &caller.media.providers;
    match known {
        Some(provider) => {
            providers
                .route_to(
                    &task.person,
                    caller.allowed(gateway),
                    &provider,
                    &MediaOperation::Upload,
                    None,
                )
                .await
        }
        None => {
            let route = providers
                .route(
                    &task.person,
                    caller.allowed(gateway),
                    &MediaOperation::Upload,
                    None,
                    None,
                )
                .await?;
            let bound = store
                .bind_task_provider(&task.person, task.id, &route.provider)
                .map_err(|e| service_failure(&e))?;
            if bound == route.provider {
                Ok(route)
            } else {
                providers
                    .route_to(
                        &task.person,
                        caller.allowed(gateway),
                        &bound,
                        &MediaOperation::Upload,
                        None,
                    )
                    .await
            }
        }
    }
}

/// 提供方那边的失败记到任务上（该退避的退避、不退避的直接失败），再原样回给设备。
pub(super) fn fail_task(caller: &Caller, task: &MediaTask, failure: MediaFailure) -> Response {
    if let Err(e) = caller.media.tasks.fail(task.id, failure.clone()) {
        tracing::warn!(task = %task.id, error = %e, "提供方的失败没记到任务上");
    }
    reply(&failure)
}

pub(in crate::gateway::media) async fn upload_start(
    State(gateway): State<Arc<Gateway>>,
    Extension(caller): Extension<Caller>,
    Path((id, item)): Path<(String, String)>,
) -> Response {
    let task = match parse_task(&id).and_then(|task| own_task(&caller, task)) {
        Ok(task) => task,
        Err(failure) => return reply(&failure),
    };
    let entry = match upload_item(&task, &item) {
        Ok(entry) => entry,
        Err(failure) => return reply(&failure),
    };
    // 已经收尾的不再找提供方：它那边的上传号收尾后就没了，再查会被当成过期重开一份。
    if matches!(entry.state, ItemState::Done | ItemState::Skipped) {
        return offset(StatusCode::OK, entry.size);
    }
    // 先选好提供方再开始：配额按那家记，进 `Preparing` 时要知道是哪家。选不出来的失败等任务开始后再记，
    // 和传到一半出错一样走退避。
    let route = upload_route(&gateway, &caller, &task).await;
    let provider = route.as_ref().ok().map(|route| route.provider.as_str());
    if let Err(e) = caller.media.tasks.begin(task.id, provider) {
        return reply(&service_failure(&e));
    }
    let opened = match route {
        Ok(route) => open_upload(&caller, &route, &task, &entry).await,
        Err(failure) => Err(failure),
    };
    match opened {
        Ok(at) => offset(StatusCode::OK, at),
        Err(failure) => fail_task(&caller, &task, failure),
    }
}

/// 有号先查断点，没号或提供方不认就开新的；回当前偏移，并记到这一项上。已经收满（零字节的项、上次写完
/// 还没来得及收尾）就顺手收尾。
pub(super) async fn open_upload(
    caller: &Caller,
    route: &ProviderRoute,
    task: &MediaTask,
    entry: &UploadItem,
) -> Reply<u64> {
    let store = &caller.media.store;
    let binding = store
        .upload_binding(&task.person, task.id, &entry.item_id)
        .map_err(|e| service_failure(&e))?
        .filter(|binding| binding.provider == route.provider);
    if let Some(binding) = binding
        && let Some(at) = route
            .client
            .upload_offset(&task.person, &binding.upload_id)
            .await?
    {
        advance(caller, task, &entry.item_id, at)?;
        if at >= entry.size {
            finish(caller, route, task, &entry.item_id, &binding.upload_id).await?;
        }
        return Ok(at);
    }
    let start = UploadStart {
        path: entry.path.clone(),
        size: entry.size,
        checksum: entry.checksum.clone(),
        taken_at: entry.taken_at,
        live_video_checksum: None,
    };
    let created = route.client.start_upload(&task.person, &start).await?;
    store
        .bind_upload(
            &task.person,
            task.id,
            &entry.item_id,
            &UploadBinding {
                provider: route.provider.clone(),
                upload_id: created.upload_id.clone(),
            },
        )
        .map_err(|e| service_failure(&e))?;
    advance(caller, task, &entry.item_id, created.upload_offset)?;
    if created.upload_offset >= entry.size {
        finish(caller, route, task, &entry.item_id, &created.upload_id).await?;
    }
    Ok(created.upload_offset)
}

/// 让提供方收尾，这一项记完成；检查和上传之间别处传了同一张的，提供方说重复，记跳过，不算失败
/// （ADR-0113 第 9 节）。
pub(super) async fn finish(
    caller: &Caller,
    route: &ProviderRoute,
    task: &MediaTask,
    item: &str,
    upload_id: &str,
) -> Reply<()> {
    let finished = route.client.finish_upload(&task.person, upload_id).await?;
    let tasks = &caller.media.tasks;
    let recorded = if finished.duplicate {
        tasks.skip_item(task.id, item)
    } else {
        tasks.finish_item(task.id, item, &route.provider)
    };
    recorded.map(|_| ()).map_err(|e| service_failure(&e))
}

pub(in crate::gateway::media) fn advance(
    caller: &Caller,
    task: &MediaTask,
    item: &str,
    at: u64,
) -> Reply<()> {
    caller
        .media
        .tasks
        .advance_item(task.id, item, at)
        .map(|_| ())
        .map_err(|e| service_failure(&e))
}
