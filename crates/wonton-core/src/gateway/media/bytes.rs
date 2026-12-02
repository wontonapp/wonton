//! 上传、下载的字节路由（ADR-0113 第 2 节“字节路径”）和条目浏览：核心流式转给提供方，不落盘也不解码。
//!
//! - `POST /tasks/{id}/uploads/{item}`：无体。还没有上传号就用任务里的这一项补体向提供方开一个、记下号；
//!   有号先 `HEAD` 查断点，提供方不认（404）就重开。回当前 `upload_offset`。
//! - `PATCH /tasks/{id}/uploads/{item}`：按记下的号续写，体和 `Content-Range` 原样过；偏移对不上回 409 带
//!   当前偏移；收满就让提供方收尾，这一项记完成。
//! - `GET /tasks/{id}/items/{item}/content`：下载任务的字节，`Range`/`If-Range` 原样过。
//!
//! 播放的流在 [`super::streams`]。列出的条目由核心填 `source`；有封面的，`artwork_url` 换成核心的封面路由
//! （手机连不到提供方）。

use serde::Deserialize;
use wonton_protocol::media::MediaKind;
use wonton_protocol::media::provider::ArtworkKind;

mod common;
mod download;
mod listing;
mod upload;
mod write;

pub(super) use common::pass;
pub(super) use download::content;
pub(super) use listing::{artwork, items};
pub(super) use upload::upload_start;
pub(super) use write::upload_write;

/// 取封面的查询串：`kind`、`source` 用来选提供方，`type`、`width` 原样转给它。
#[derive(Deserialize)]
pub(super) struct ArtworkRequest {
    kind: MediaKind,
    #[serde(default)]
    source: Option<String>,
    #[serde(rename = "type", default)]
    artwork: Option<ArtworkKind>,
    #[serde(default)]
    width: Option<u32>,
}
