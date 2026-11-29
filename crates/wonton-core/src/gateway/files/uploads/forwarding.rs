use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::body::Body;
use axum::extract::Request;
use axum::response::Response;
use http_body_util::BodyExt;
use hyper::Method;
use hyper::header::HeaderValue;
use wonton_protocol::{FILES_HEADER, FileFailure, FileId};

use super::super::Caller;
use super::{DEVICE_HEADER, METHOD_OVERRIDE, TUSD_CONTROL_TIMEOUT, UPLOAD_ID_HEADER};
use crate::files::{Failure, device_label};
use crate::gateway::{Gateway, client_addr, proxy};
use crate::l10n;
use crate::plugin::languages::Languages;

/// 转发给 tusd。
pub(super) async fn forward(
    gateway: &Gateway,
    caller: &Caller,
    mut req: Request,
    new: Option<&FileId>,
    langs: &Languages,
) -> Result<Response, Failure> {
    let authority = gateway.tusd.as_deref().ok_or_else(|| {
        Failure::new(
            FileFailure::ServiceUnavailable,
            l10n::text(langs, "files-tusd-unconfigured", &[]),
        )
    })?;
    let method = req.method().clone();
    let headers = req.headers_mut();
    headers.remove(FILES_HEADER);
    headers.remove(METHOD_OVERRIDE);
    headers.remove(UPLOAD_ID_HEADER);
    if let Some(new) = new
        && let Ok(new) = HeaderValue::from_str(new.as_str())
    {
        headers.insert(UPLOAD_ID_HEADER, new);
    }
    if let Ok(device) = HeaderValue::from_str(&device_label(&caller.device)) {
        headers.insert(DEVICE_HEADER, device);
    }
    let fwd = proxy::Forwarded {
        web_user: None,
        client: client_addr(&req),
        scheme: &gateway.public.scheme,
        external_url: None,
    };
    let endpoint = crate::plugin::upstreams::Endpoint::Tcp(authority.to_owned());
    let target = proxy::Target {
        endpoint: &endpoint,
        name: "tusd",
    };
    let unavailable = |why: String| Failure::new(FileFailure::ServiceUnavailable, why);
    // 转发失败可能是客户端自己断了，那不算 tusd 的问题。
    let broke = Arc::new(AtomicBool::new(false));
    let watching = broke.clone();
    let req = req.map(|body| {
        Body::new(body.map_err(move |e| {
            watching.store(true, Ordering::Relaxed);
            e
        }))
    });
    let forwarded = proxy::forward_or(&gateway.system_http, target, req, fwd, langs);
    let forwarded = if matches!(method, Method::HEAD | Method::DELETE) {
        tokio::time::timeout(TUSD_CONTROL_TIMEOUT, forwarded)
            .await
            .map_err(|_| unavailable(format!("tusd {TUSD_CONTROL_TIMEOUT:?} 内没有回答")))?
    } else {
        forwarded.await
    };
    forwarded.map_err(|e| tusd_failure(broke.load(Ordering::Relaxed), e, langs))
}

fn tusd_failure(broke: bool, error: proxy::ForwardError, langs: &Languages) -> Failure {
    if broke {
        return Failure::new(
            FileFailure::InvalidInput,
            format!("请求体没有传完，客户端可能断开了：{error}"),
        );
    }
    match error {
        // 沿用 service_unavailable：整套服务重启的几秒里客户端会暂停后接着传（`pausable`），
        // tusd 卡住超过期限时重试同样成立，不为它新加协议类别。
        proxy::ForwardError::Unreachable(e) => {
            Failure::new(FileFailure::ServiceUnavailable, format!("连不上 tusd：{e}"))
        }
        proxy::ForwardError::SystemResolution(e) => Failure::new(FileFailure::UpstreamError, e),
        proxy::ForwardError::HeaderTimeout => Failure::new(
            FileFailure::ServiceUnavailable,
            l10n::text(langs, "files-tusd-timeout", &[]),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tusd_failures_stay_in_their_own_kinds() {
        let langs = Languages::from_header(None);
        for (broke, error, kind) in [
            (
                false,
                proxy::ForwardError::Unreachable("连不上".into()),
                FileFailure::ServiceUnavailable,
            ),
            (
                false,
                proxy::ForwardError::HeaderTimeout,
                FileFailure::ServiceUnavailable,
            ),
            (
                true,
                proxy::ForwardError::HeaderTimeout,
                FileFailure::InvalidInput,
            ),
        ] {
            let failure = tusd_failure(broke, error, &langs);
            assert_eq!(failure.kind, kind);
        }
    }
}
