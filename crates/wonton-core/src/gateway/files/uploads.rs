//! 上传（ADR-0020 的“上传”）：设备经 tus 1.0 传字节，这里鉴权后转发给 tusd，tusd 经钩子问核心。
//!
//! | 方法 | 地址 | 说明 |
//! | --- | --- | --- |
//! | POST | `<base>/_wonton/files/uploads/` | 创建上传。核心发编号，放不下时 507 `storage_full` |
//! | HEAD、PATCH、DELETE | `<base>/_wonton/files/uploads/{id}` | 问进度、接着传、取消 |
//! | POST | `files-hooks.wonton.internal/` | tusd 的 HTTP 钩子 |
//!
//! tusd 对协议错误（比如偏移对不上）的响应原样转给客户端：那是 tus 协议的一部分。钩子没有鉴权头，凭据是 TCP 来源：
//! 同推送代理，只接受 tusd 的地址，隧道、局域网和插件网络来的都拒绝。

mod create;
mod forwarding;
mod hook;
mod protocol;
mod resume;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::routing::{head, post};

use self::create::create;
use self::forwarding::forward;
pub(in crate::gateway) use self::hook::hook_request;
use self::protocol::{
    already_finished, cancelled_response, check_tus, finished_response, header_u64,
};
use self::resume::resume;

use super::super::Gateway;

const TUS_RESUMABLE: &str = "tus-resumable";
const UPLOAD_OFFSET: &str = "upload-offset";
const UPLOAD_LENGTH: &str = "upload-length";
/// 网关告诉 tusd（再经钩子告诉核心）这个上传的编号。客户端带的这个头会被去掉。
const UPLOAD_ID_HEADER: &str = "x-wonton-upload-id";
/// 网关告诉 tusd（再经钩子告诉核心）是哪台设备在传。客户端带的这个头会被去掉。
const DEVICE_HEADER: &str = "x-wonton-device";
/// tusd 认这个头，这里用不上，不让客户端改方法。
const METHOD_OVERRIDE: &str = "x-http-method-override";
/// 钩子请求体的上限：只有上传信息和请求头。
const MAX_HOOK_BYTES: usize = 1 << 20;
/// 问进度和取消最多等 tusd 这么久：取消占着这个上传的队，tusd 卡住不能把放文件也卡住。传字节的 PATCH 没有上限。
const TUSD_CONTROL_TIMEOUT: Duration = if cfg!(test) {
    Duration::from_secs(2)
} else {
    Duration::from_secs(30)
};

pub(super) fn routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route("/_wonton/files/uploads/", post(create))
        .route(
            "/_wonton/files/uploads/{id}",
            head(resume).patch(resume).delete(resume),
        )
}
