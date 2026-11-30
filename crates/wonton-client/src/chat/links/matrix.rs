use percent_encoding::percent_decode_str;
use url::Url;
use wonton_protocol::MatrixTarget;

/// matrix.to 的用户、房间和事件永久链接。别的 matrix.to 地址（没有片段、指向客户端选择页的）是外部网页。
pub(crate) fn matrix_target(url: &Url) -> Option<MatrixTarget> {
    if !matches!(url.scheme(), "http" | "https") || url.host_str()? != "matrix.to" {
        return None;
    }
    // matrix.to 把 via 等查询参数放在片段里；它们不是 Matrix 标识的一部分。
    let fragment = url.fragment()?.split('?').next()?;
    let fragment = percent_decode_str(fragment).decode_utf8().ok()?;
    let path = fragment.strip_prefix('/')?;
    let (id, event) = match path.split_once('/') {
        Some((id, rest)) => (id, Some(rest)),
        None => (path, None),
    };
    let event_id = match event {
        None => None,
        Some(id) if id.strip_prefix('$').is_some_and(|name| !name.is_empty()) => {
            Some(id.to_owned())
        }
        Some(_) => return None,
    };
    let (sigil, name) = id.split_at_checked(1)?;
    let (local, server) = name.split_once(':')?;
    if local.is_empty() || server.is_empty() {
        return None;
    }
    match sigil {
        "@" => Some(MatrixTarget::User {
            user_id: id.to_owned(),
        }),
        "#" | "!" => Some(MatrixTarget::Room {
            room_id: id.to_owned(),
            event_id,
        }),
        _ => None,
    }
}
