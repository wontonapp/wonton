use std::time::Duration;

use super::slots;

/// `resources/read` 最多读这么多（插件规范）。
pub const MAX_RESOURCE_BYTES: usize = 32 << 20;
/// `wonton__view_file` 的文本分支最多读这么多字节：只看开头，不把整个文件读进内存。
pub const MAX_TEXT_PREVIEW_BYTES: usize = 64 << 10;
/// 拿到名额以后，读做缩略图的原文件最多这么久。
pub(super) const THUMBNAIL_READ_TIMEOUT: Duration = Duration::from_secs(90);
// 里面的 `resources/read` 要先超时，那次超时才算到插件头上（`Upstreams::timed_out`）；它前面等名额的时间有自己的期限和错误。
const _: () = assert!(
    crate::mcp::upstream::READ_BUDGET.as_secs() + slots::SLOT_WAIT.as_secs()
        < THUMBNAIL_READ_TIMEOUT.as_secs(),
    "缩略图的期限要比等名额加读资源的长"
);
/// 一个工具结果的预览一共等多久（ADR-0020 的“预览”）。
pub(super) const PREVIEW_BUDGET: Duration = Duration::from_secs(10);
