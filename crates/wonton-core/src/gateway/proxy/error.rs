use axum::response::Response;
use hyper::StatusCode;

use super::super::pages;
use crate::l10n;
use crate::plugin::languages::Languages;

/// 上游转发失败的原因：给调用方按自己的格式回错误（比如 Matrix 的 JSON），不在转发层拼响应。
#[derive(Debug)]
pub enum ForwardError {
    /// 连不上上游，或请求发不出去。
    Unreachable(String),
    SystemResolution(String),
    /// 请求体发完后，上游迟迟没有回响应头。
    HeaderTimeout,
}

impl ForwardError {
    pub(in crate::gateway) fn response(
        self,
        name: &str,
        langs: &Languages,
        format: pages::Format,
    ) -> Response {
        match self {
            Self::SystemResolution(e) => pages::error(
                StatusCode::BAD_GATEWAY,
                "upstream_unreachable",
                &e,
                langs,
                format,
            ),
            Self::Unreachable(e) => pages::error(
                StatusCode::BAD_GATEWAY,
                "upstream_unreachable",
                &l10n::text(
                    langs,
                    "gateway-upstream-unreachable",
                    &[("name", name.into()), ("error", e.as_str().into())],
                ),
                langs,
                format,
            ),
            Self::HeaderTimeout => pages::error(
                StatusCode::GATEWAY_TIMEOUT,
                "upstream_timeout",
                &l10n::text(langs, "gateway-upstream-timeout", &[("name", name.into())]),
                langs,
                format,
            ),
        }
    }
}

impl std::fmt::Display for ForwardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(e) | Self::SystemResolution(e) => f.write_str(e),
            Self::HeaderTimeout => f.write_str("迟迟没有回应（超过响应头期限）"),
        }
    }
}
