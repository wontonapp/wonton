//! 转发给 Tuwunel：只转客户端和媒体接口，错误按 Matrix 的格式回。

use super::super::{Gateway, client_addr, proxy};
use super::errors::{KIND_UNAVAILABLE, UNAVAILABLE, matrix_error};
use super::paths::{is_ambiguous, is_client_api};
use axum::extract::Request;
use axum::response::Response;
use hyper::StatusCode;

/// 只转发客户端接口，先挡住可能被上游读成别的路径的写法。
pub(super) async fn forward_client_api(gateway: &Gateway, req: Request) -> Response {
    // 转发层只在路径不合法时出一页 HTML 错误页；Matrix 的文字不在本批范围，这里只给它请求的语言。
    let langs = super::super::api::languages(req.headers());
    let path = req.uri().path();
    if is_ambiguous(path) {
        return matrix_error(
            StatusCode::BAD_REQUEST,
            "M_UNRECOGNIZED",
            "invalid_input",
            "路径里不能有 . 或 .. 段、反斜杠，以及编码过的 .、/、\\",
        );
    }
    if !is_client_api(path) {
        return matrix_error(
            StatusCode::NOT_FOUND,
            "M_UNRECOGNIZED",
            "not_found",
            "这里只转发 Matrix 客户端接口（/_matrix/client/、/_matrix/media/）",
        );
    }
    let Some(matrix) = &gateway.matrix else {
        return matrix_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "M_UNKNOWN",
            KIND_UNAVAILABLE,
            UNAVAILABLE,
        );
    };
    let fwd = proxy::Forwarded {
        web_user: None,
        client: client_addr(&req),
        scheme: &gateway.public.scheme,
        external_url: None,
    };
    let endpoint = crate::plugin::upstreams::Endpoint::Tcp(matrix.authority().to_owned());
    let target = proxy::Target {
        endpoint: &endpoint,
        name: "Tuwunel",
    };
    match proxy::forward_or(&gateway.system_http, target, req, fwd, &langs).await {
        Ok(response) => response,
        Err(e) => matrix_forward_error(e),
    }
}

/// Matrix 接口本身不走响应头期限，但匹配要写全：期限如果放开，错误也按 Matrix 的 JSON 格式回。
pub(super) fn matrix_forward_error(error: proxy::ForwardError) -> Response {
    match error {
        proxy::ForwardError::Unreachable(e) | proxy::ForwardError::SystemResolution(e) => {
            matrix_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "M_UNKNOWN",
                KIND_UNAVAILABLE,
                &format!("Tuwunel 暂时无法访问：{e}"),
            )
        }
        proxy::ForwardError::HeaderTimeout => matrix_error(
            StatusCode::GATEWAY_TIMEOUT,
            "M_UNKNOWN",
            "upstream_timeout",
            "Tuwunel 迟迟没有回应，可以稍后重试",
        ),
    }
}
