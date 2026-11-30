//! `media_source` 能力的核心侧客户端（ADR-0113“媒体源契约”）：每个请求都带凭据和 `X-Wonton-User`，
//! 非 2xx 一律折成 [`MediaFailure`]。提供方回了信封就照它的码，没回就按状态码归类；连不上算
//! `plugin_unavailable`，2xx 却读不懂算 `protocol`。
//!
//! 地址和凭据由 [`crate::media::provider`] 选好传进来，客户端不认插件。提供方在宿主网络时走 unix 套接字
//! （ADR-0053 的“访问”）。字节（上传分片、下载、取流）不经这里，由网关流式转发。

mod browse;
mod client;
mod failure;
mod playback;
mod uploads;

use wonton_protocol::media::MediaFailure;

pub(crate) use self::client::MediaSourceClient;
pub(crate) use self::failure::failure;
#[allow(unused_imports)] // 保留原来的导出面，眼下只在模块内部用。
pub(crate) use self::failure::failure_from;

pub(crate) type Reply<T> = Result<T, MediaFailure>;

/// 续写的结果：偏移对上了（200）还是对不上（409），以及提供方此刻的偏移。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PatchOutcome {
    pub conflict: bool,
    pub offset: u64,
}
