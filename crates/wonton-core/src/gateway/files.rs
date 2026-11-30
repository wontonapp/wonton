//! 文件接口（ADR-0020 的“接口”），都在核心地址上，只接受经隧道的已配对设备，还要带 `X-Wonton-Files: 1`：
//!
//! | 方法 | 路径 | 说明 |
//! | --- | --- | --- |
//! | GET | `/_wonton/files/{id}` | 文件信息 |
//! | GET、HEAD | `/_wonton/files/{id}/content` | 字节。支持 `Range`、`If-Range`，带强 `ETag` |
//! | GET | `/_wonton/files/{id}/thumbnail` | 长边 800 像素的 JPEG |
//! | POST | `/_wonton/files/{id}/grants` | 请求体 `{"room": …}`，返回 `{"bots": […]}`：把这个房间的 Bot 加进访问范围，还记下房间和授权人 |
//! | DELETE | `/_wonton/files/{id}/grants/{bot}` | 把这个 Bot 移出访问范围 |
//! | POST | `/_wonton/files/{id}/send-to-devices` | 把链接发到“Wonton”私聊 |
//! | DELETE | `/_wonton/files/{id}` | 删掉编号，设备上传的文件核对后连文件一起删 |
//!
//! 隧道身份随 WebView 的每个请求自动带上，跨站带自定义请求头却要先过预检，这里不回 CORS 头，插件网页因此碰不到这些接口。
//! 上传在 [`uploads`]。文件内容不可信：响应一律 `nosniff`、`CSP: sandbox`，只有媒体写真实类型。
//!
//! 设备和权限的检查、编号解析在 `guard`，文件信息和授权的接口在 `metadata`，字节和相关的响应头在 `content`，错误响应在 `response`。

mod content;
mod guard;
mod metadata;
#[cfg(test)]
mod private_tests;
mod response;
mod uploads;

use std::sync::Arc;

use axum::Router;
use axum::middleware;
use axum::response::Response;
use axum::routing::{delete as delete_route, get, post};
use hyper::header::{self, HeaderName, HeaderValue};

use super::Gateway;

use content::{content, thumbnail};
use guard::{Caller, parse_id, require_device};
use metadata::{delete, grant, info, revoke, send_to_devices};

pub(super) use response::failure;
use response::respond;
pub(super) use uploads::hook_request;

const NO_SNIFF: (HeaderName, HeaderValue) = (
    header::X_CONTENT_TYPE_OPTIONS,
    HeaderValue::from_static("nosniff"),
);

pub fn routes(gateway: Arc<Gateway>) -> Router<Arc<Gateway>> {
    Router::new()
        .route("/_wonton/files/{id}", get(info).delete(delete))
        .route("/_wonton/files/{id}/content", get(content))
        .route("/_wonton/files/{id}/thumbnail", get(thumbnail))
        .route("/_wonton/files/{id}/grants", post(grant))
        .route("/_wonton/files/{id}/grants/{bot}", delete_route(revoke))
        .route("/_wonton/files/{id}/send-to-devices", post(send_to_devices))
        .merge(uploads::routes())
        .layer(middleware::from_fn_with_state(gateway, require_device))
        .layer(middleware::map_response(no_sniff))
}

async fn no_sniff(mut response: Response) -> Response {
    let (name, value) = NO_SNIFF;
    response.headers_mut().insert(name, value);
    response
}
