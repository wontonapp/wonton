use hyper::Method;

use super::super::matrix::percent_decode;

/// 数得上的发送事件类型：只有这三种算 Bot 在说话。
const COUNTED_TYPES: [&str; 3] = ["m.room.message", "m.room.encrypted", "m.sticker"];

/// 数得上的发送（设备和 Bot 都用）：返回百分号解码后的房间 ID 和请求里的 txn。
pub(super) fn counted_send(method: &Method, path: &str) -> Option<(String, String)> {
    if *method != Method::PUT {
        return None;
    }
    let rest = path.strip_prefix("/_matrix/client/")?;
    let mut segments = rest.split('/');
    match segments.next() {
        Some(version) if !version.is_empty() => {}
        _ => return None,
    }
    if segments.next()? != "rooms" {
        return None;
    }
    let room = room_id(segments.next()?)?;
    if segments.next()? != "send" {
        return None;
    }
    let kind = String::from_utf8(percent_decode(segments.next()?)).ok()?;
    if !COUNTED_TYPES.contains(&kind.as_str()) {
        return None;
    }
    let txn = segments.next()?;
    if txn.is_empty() || segments.next().is_some() {
        return None;
    }
    Some((room, txn.to_owned()))
}

/// 设备入口用：是不是数得上的发送，返回房间 ID。
pub(crate) fn counted_room(method: &Method, path: &str) -> Option<String> {
    counted_send(method, path).map(|(room, _)| room)
}

/// 百分号解码一个路径参数；空的或解出来不是 UTF-8 的都不是合法的房间 ID。
fn room_id(segment: &str) -> Option<String> {
    if segment.is_empty() {
        return None;
    }
    String::from_utf8(percent_decode(segment)).ok()
}
