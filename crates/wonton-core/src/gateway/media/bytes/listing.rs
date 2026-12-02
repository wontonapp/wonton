//! 条目浏览和封面：`GET /items` 按种类列条目，`GET /items/{id}/artwork` 转封面、海报、缩略图的字节。

use std::sync::Arc;

use axum::Extension;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Json, Response};
use hyper::Method;
use hyper::header::HeaderMap;
use wonton_protocol::media::api;
use wonton_protocol::media::provider::{ArtworkQuery, ItemsQuery, item_artwork_path};
use wonton_protocol::media::{MediaFailureCode, MediaOperation};

use super::super::{Caller, MediaQuery, reply};
use super::ArtworkRequest;
use super::common::pass;
use crate::gateway::Gateway;
use crate::plugin::media_source::failure;

/// 按种类列条目，转给这个种类的提供方。
pub(in crate::gateway::media) async fn items(
    State(gateway): State<Arc<Gateway>>,
    Extension(caller): Extension<Caller>,
    MediaQuery(query): MediaQuery<ItemsQuery>,
) -> Response {
    let listed = async {
        let kind = query
            .kind
            .clone()
            .ok_or_else(|| failure(MediaFailureCode::Protocol, "列条目要带 kind"))?;
        let route = caller
            .media
            .providers
            .route(
                &caller.person,
                caller.allowed(&gateway),
                &MediaOperation::List,
                Some(&kind),
                query.source.as_deref(),
            )
            .await?;
        let upstream = ItemsQuery {
            source: None,
            ..query.clone()
        };
        let mut page = route.client.items(&caller.person, &upstream).await?;
        // 来源由核心填，提供方自己填的不算数。提供方的封面地址手机连不到，也不跟着它走：有图就换成
        // 核心的封面路由，核心再按契约的 `GET /items/{id}/artwork` 去取。
        for item in &mut page.items {
            item.source = Some(route.provider.clone());
            if item.artwork_url.is_some() {
                item.artwork_url = Some(api::item_artwork_path(item, &ArtworkQuery::default()));
            }
        }
        Ok(page)
    };
    match listed.await {
        Ok(page) => Json(page).into_response(),
        Err(failure) => reply(&failure),
    }
}

/// 封面、海报、缩略图的字节，转给这个种类的提供方。
pub(in crate::gateway::media) async fn artwork(
    State(gateway): State<Arc<Gateway>>,
    Extension(caller): Extension<Caller>,
    Path(item): Path<String>,
    MediaQuery(request): MediaQuery<ArtworkRequest>,
    headers: HeaderMap,
) -> Response {
    let fetched = async {
        let route = caller
            .media
            .providers
            .route(
                &caller.person,
                caller.allowed(&gateway),
                &MediaOperation::List,
                Some(&request.kind),
                request.source.as_deref(),
            )
            .await?;
        let size = ArtworkQuery {
            artwork: request.artwork,
            width: request.width,
        };
        route
            .client
            .forward(
                &caller.person,
                Method::GET,
                &item_artwork_path(&item, &size),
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
