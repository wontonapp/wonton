use axum::extract::Request;
use axum::response::Response;
use hyper::StatusCode;
use hyper::header;

use super::super::matrix::matrix_error;
use crate::clients::state::Kind;

/// 8484 上的错误都走网关的形状（类别在响应头里，文案四种语言）；只有「这个名字这里不伺候」的 421
/// 沿用监听里 Matrix 的形状：名字空间是入口容器按 crt-list 分的，到不了这里的多半不是插件的名字。
pub(super) fn misdirected() -> Response {
    matrix_error(
        StatusCode::MISDIRECTED_REQUEST,
        "M_UNRECOGNIZED",
        "invalid_host",
        "入口只伺候本机服务器名和插件的入口名字",
    )
}

/// 插件主机名：`<标签>.<后缀>` 是公网入口，`<标签>.lan.<后缀>` 是局域网入口，带端口的形式照认
/// （入口容器已把 Host 的主机段和 SNI 比过）。其余——外来域、裸后缀、多段标签——都不是插件名字。
pub(in crate::gateway) fn split_host(req: &Request, suffix: &str) -> Option<(String, Kind)> {
    let mut hosts = req.headers().get_all(header::HOST).iter();
    let host = hosts.next()?.to_str().ok()?;
    if hosts.next().is_some() {
        return None;
    }
    let name = match host.rsplit_once(':') {
        Some((name, port))
            if !port.is_empty()
                && port.bytes().all(|b| b.is_ascii_digit())
                && !name.contains(':') =>
        {
            name
        }
        _ => host,
    };
    if name.is_empty() || name.contains('@') || name.ends_with('.') {
        return None;
    }
    let name = name.to_ascii_lowercase();
    let suffix = suffix.to_ascii_lowercase();
    if let Some(label) = name.strip_suffix(&format!(".lan.{suffix}")) {
        return single_label(label).map(|label| (label, Kind::Lan));
    }
    let label = name.strip_suffix(&format!(".{suffix}"))?;
    single_label(label).map(|label| (label, Kind::Public))
}

fn single_label(label: &str) -> Option<String> {
    (!label.is_empty() && !label.contains('.')).then(|| label.to_owned())
}

/// 入口容器的标记恰好一个，取值和主机名的形式对得上：`.lan.` ↔ `lan`（entry_haproxy 的前端名）。
pub(super) fn entry_header_matches(req: &Request, kind: Kind) -> bool {
    let mut entries = req.headers().get_all("x-wonton-entry").iter();
    let Some(value) = entries.next().and_then(|v| v.to_str().ok()) else {
        return false;
    };
    if entries.next().is_some() {
        return false;
    }
    value == kind.header_value()
}
