//! 推送明文的字节预算：按最窄的渠道（套进 APNs/FCM 的 JSON、密文再 base64）反推上限，编译期锁住。

/// APNs/FCM 的载荷上限。
pub(crate) const CHANNEL_LIMIT: usize = 4096;
/// RFC 8291 的固定开销：salt 16 + rs 4 + idlen 1 + 公钥 65 + 认证标签 16 + 分隔符 1。
pub(crate) const RFC8291_OVERHEAD: usize = 103;
/// 密文套进 APNs/FCM 的 JSON 时，aps 等外层字段和包壳的位置。
pub(crate) const JSON_ENVELOPE: usize = 512;

/// 推送明文（序列化后的完整 JSON）允许的字节数。按最窄的渠道反推：密文要套进 APNs/FCM 的 JSON、再按 base64 涨
/// 三分之一；UnifiedPush 直接把密文当请求体，按这里更小的值发也放得下（1–4096 字节，明文上限 3993）。
pub const MAX_PLAINTEXT_BYTES: usize = 2 * 1024;
const _: () = assert!(
    (MAX_PLAINTEXT_BYTES + RFC8291_OVERHEAD).div_ceil(3) * 4 + JSON_ENVELOPE <= CHANNEL_LIMIT,
    "the plaintext no longer fits the push budget after base64"
);

/// 正文最多留多少个字符。长消息只放开头一段，剩下的点开后再取；截断处不加省略号。
pub const MAX_BODY_CHARS: usize = 120;
