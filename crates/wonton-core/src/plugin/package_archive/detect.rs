//! 按内容认压缩包格式。

/// 压缩包最多这么大（网关的请求体上限）。
#[allow(clippy::cast_possible_truncation)]
pub const MAX_ARCHIVE_BYTES: usize = wonton_protocol::MAX_PLUGIN_ARCHIVE_BYTES as usize;

pub(super) const GZIP_MAGIC: &[u8] = &[0x1f, 0x8b];
pub(super) const ZIP_MAGIC: &[u8] = b"PK\x03\x04";
pub(super) const ZIP_EMPTY_MAGIC: &[u8] = b"PK\x05\x06";
const TAR_MAGIC: &[u8] = b"ustar";
const TAR_MAGIC_OFFSET: usize = 257;

/// 请求体是压缩包，而不是 compose 文本。
pub fn is_archive(body: &[u8]) -> bool {
    body.starts_with(GZIP_MAGIC)
        || body.starts_with(ZIP_MAGIC)
        || body.starts_with(ZIP_EMPTY_MAGIC)
        || body
            .get(TAR_MAGIC_OFFSET..TAR_MAGIC_OFFSET + TAR_MAGIC.len())
            .is_some_and(|magic| magic == TAR_MAGIC)
}
