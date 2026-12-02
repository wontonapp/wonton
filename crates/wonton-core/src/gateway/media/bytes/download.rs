//! `GET /tasks/{id}/items/{item}/content`：下载任务的字节，`Range`/`If-Range` 原样转给提供方。

use std::sync::Arc;

use axum::Extension;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::response::Response;
use hyper::Method;
use hyper::header::HeaderMap;
use wonton_protocol::media::provider::item_download_path;
use wonton_protocol::media::{
    MediaFailureCode, MediaKind, MediaOperation, MediaTask, TaskKind, TaskTarget,
};

use super::super::tasks::{own_task, parse_task};
use super::super::{Caller, reply, service_failure};
use super::common::{Reply, pass};
use crate::gateway::Gateway;
use crate::media::provider::ProviderRoute;
use crate::plugin::media_source::failure;

pub(in crate::gateway::media) async fn content(
    State(gateway): State<Arc<Gateway>>,
    Extension(caller): Extension<Caller>,
    Path((id, item)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let fetched = async {
        let task = own_task(&caller, parse_task(&id)?)?;
        let TaskTarget::Download(target) = &task.target else {
            return Err(failure(MediaFailureCode::Protocol, "这不是下载任务"));
        };
        if task.kind != TaskKind::Download || target.id != item {
            return Err(failure(
                MediaFailureCode::MediaGone,
                format!("任务里没有 {item} 这一项"),
            ));
        }
        let known = caller
            .media
            .store
            .task_provider(&task.person, task.id)
            .map_err(|e| service_failure(&e))?;
        let providers = &caller.media.providers;
        let route = match known {
            Some(provider) => {
                download_route(&gateway, &caller, &task, &target.kind, &provider).await?
            }
            None => {
                let route = providers
                    .route(
                        &task.person,
                        caller.allowed(&gateway),
                        &MediaOperation::Download,
                        Some(&target.kind),
                        target.source.as_deref(),
                    )
                    .await?;
                let bound = caller
                    .media
                    .store
                    .bind_task_provider(&task.person, task.id, &route.provider)
                    .map_err(|e| service_failure(&e))?;
                if bound == route.provider {
                    route
                } else {
                    download_route(&gateway, &caller, &task, &target.kind, &bound).await?
                }
            }
        };
        // 设备来取字节就是开始下了：排队的进 `Running`，之后报进度、写完都从这里接着走。
        caller
            .media
            .tasks
            .begin(task.id, Some(&route.provider))
            .map_err(|e| service_failure(&e))?;
        route
            .client
            .forward(
                &task.person,
                Method::GET,
                &item_download_path(&item),
                pass(&headers),
                Body::empty(),
            )
            .await
    };
    match fetched.await {
        Ok(response) => response,
        Err(failure) => reply(&failure),
    }
}

/// 下载任务记下的那家，按下载和条目的种类核对。
async fn download_route(
    gateway: &Gateway,
    caller: &Caller,
    task: &MediaTask,
    kind: &MediaKind,
    provider: &str,
) -> Reply<ProviderRoute> {
    caller
        .media
        .providers
        .route_to(
            &task.person,
            caller.allowed(gateway),
            provider,
            &MediaOperation::Download,
            Some(kind),
        )
        .await
}
