//! 客户端路径的判断：只放行客户端和媒体接口，挡住上游可能读成别的路径的写法。

/// 只转发客户端接口和媒体接口；联邦接口（`/_matrix/federation/`、`/_matrix/key/`）和管理接口
/// （`/_synapse/admin/`）不转。先用 [`is_ambiguous`] 挡住可能被上游读成别的路径的写法。
pub(super) fn is_client_api(path: &str) -> bool {
    ["/_matrix/client/", "/_matrix/media/"]
        .iter()
        .any(|prefix| path.starts_with(prefix))
}

/// 上游可能把这些写法规范化成另一条路径，绕过前缀判断到达管理接口：按字面的 `/` 切段，百分号解码后是 `.` 或
/// `..` 的段（包括 `%2e%2e`、`.%2e`），以及反斜杠。实测 Tuwunel v1.9.4 都不规范化，这一层是纵深防御，不能误伤
/// 合法请求：编码过的 `/`、`\`（`%2F`、`%5C`）放行。ruma 把路径参数里的 `/`、`\` 编成它们，而 Megolm 会话 ID
/// 是标准 base64，大约一半带 `/`，按会话取密钥备份（`GET /_matrix/client/v3/room_keys/keys/{房间}/{会话}`）
/// 要用到。
pub(crate) fn is_ambiguous(path: &str) -> bool {
    path.contains('\\')
        || path
            .split('/')
            .any(|segment| matches!(percent_decode(segment).as_slice(), b"." | b".."))
}

/// 百分号解码一段路径：`%XX` 换成字节，不成对的 `%` 原样保留。
pub(crate) fn percent_decode(segment: &str) -> Vec<u8> {
    let hex = |b: u8| (b as char).to_digit(16).and_then(|d| u8::try_from(d).ok());
    let mut out = Vec::with_capacity(segment.len());
    let mut rest = segment.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        if first == b'%'
            && let [high, low, after @ ..] = tail
            && let (Some(high), Some(low)) = (hex(*high), hex(*low))
        {
            out.push(high << 4 | low);
            rest = after;
        } else {
            out.push(first);
            rest = tail;
        }
    }
    out
}
