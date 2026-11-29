use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::Request;
use axum::response::IntoResponse;
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;
use wonton_protocol::{FILE_ERROR_HEADER, FileError, FileErrorBody, FileFailure, FileId};

use super::super::{Gateway, failure};
use super::{DEVICE_HEADER, MAX_HOOK_BYTES, UPLOAD_ID_HEADER};
use crate::files::uploads::NewUpload;
use crate::files::{Failure, Files};
use crate::gateway::{TunnelPeer, client_addr, from_service};
use crate::l10n;
use crate::plugin::languages::Languages;

/// tusd 钩子的请求体，只列用到的字段。
#[derive(Deserialize)]
struct Hook {
    #[serde(rename = "Type")]
    kind: String,
    #[serde(rename = "Event")]
    event: HookEvent,
}

#[derive(Deserialize)]
struct HookEvent {
    #[serde(rename = "Upload")]
    upload: HookUpload,
    #[serde(rename = "HTTPRequest")]
    request: HookRequest,
}

#[derive(Deserialize)]
struct HookUpload {
    /// post-finish 才有：pre-create 时还没有编号。
    #[serde(rename = "ID", default)]
    id: String,
    #[serde(rename = "Size", default)]
    size: u64,
    #[serde(rename = "SizeIsDeferred", default)]
    deferred: bool,
    #[serde(rename = "MetaData", default)]
    metadata: HashMap<String, String>,
}

#[derive(Deserialize)]
struct HookRequest {
    #[serde(rename = "Header", default)]
    header: HashMap<String, Vec<String>>,
}

impl HookRequest {
    /// tusd 用 Go 的规范写法，不靠它：请求头不分大小写。
    fn header(&self, name: &str) -> Option<&str> {
        let (_, values) = self
            .header
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))?;
        values.first().map(String::as_str)
    }

    fn device(&self) -> Option<&str> {
        self.header(DEVICE_HEADER)
    }

    fn upload_id(&self) -> Option<FileId> {
        self.header(UPLOAD_ID_HEADER)?.parse().ok()
    }

    /// 客户端请求的语言：网关把请求原样转给 tusd，钩子里的 `HTTPRequest` 带着原来的请求头。
    fn languages(&self) -> Languages {
        Languages::from_header(self.header(hyper::header::ACCEPT_LANGUAGE.as_str()))
    }
}

/// pre-create 的回答：tusd 把 `HTTPResponse` 原样转给客户端（实测，ADR-0020 的“验证结果”）。
fn hook_rejection(failed: &Failure) -> serde_json::Value {
    let body = FileErrorBody {
        error: FileError {
            kind: failed.kind,
            message: failed.message.clone(),
        },
    };
    json!({
        "RejectUpload": true,
        "HTTPResponse": {
            "StatusCode": failed.kind.http_status().unwrap_or(500),
            "Body": serde_json::to_string(&body).unwrap_or_default(),
            "Header": {
                "Content-Type": "application/json",
                "X-Content-Type-Options": "nosniff",
                FILE_ERROR_HEADER: failed.kind.as_str(),
            },
        },
    })
}

async fn pre_create(files: &Arc<Files>, event: &HookEvent) -> serde_json::Value {
    let upload = &event.upload;
    // 钩子本身没有 Accept-Language：tusd 把客户端的请求头原样带回来，按它挑语言。
    let langs = event.request.languages();
    let created = match (event.request.device(), event.request.upload_id()) {
        (Some(device), Some(id)) => {
            files
                .create_upload(
                    NewUpload {
                        id: &id,
                        name: upload.metadata.get("filename").map(String::as_str),
                        mime_type: upload.metadata.get("filetype").map(String::as_str),
                        size: (!upload.deferred).then_some(upload.size),
                        device,
                    },
                    &langs,
                )
                .await
        }
        _ => Err(Failure::new(
            FileFailure::Unauthenticated,
            l10n::text(&langs, "files-hook-not-from-gateway", &[]),
        )),
    };
    match created {
        Ok(id) => json!({"ChangeFileInfo": {"ID": id}}),
        Err(e) => hook_rejection(&e),
    }
}

/// `files-hooks.wonton.internal`：tusd 的钩子。
pub(in crate::gateway) async fn hook_request(gateway: &Gateway, req: Request) -> Response {
    // 钩子级别的拒绝不针对哪个上传，客户端看不到：按英文说。
    let langs = Languages::from_header(None);
    // 先取出来：请求体不是 Sync，拿着 `&req` 等地址查询，处理请求的 future 就不是 Send。
    let tunnel = req.extensions().get::<TunnelPeer>().is_some();
    let peer = client_addr(&req);
    let authority = gateway.tusd.as_deref();
    if tunnel || !from_service(authority, peer, "tusd").await {
        return failure(&Failure::new(
            FileFailure::PermissionDenied,
            l10n::text(&langs, "files-hook-tusd-only", &[]),
        ));
    }
    let Some(files) = &gateway.files else {
        return failure(&Failure::new(
            FileFailure::ServiceUnavailable,
            l10n::text(&langs, "files-service-disabled", &[]),
        ));
    };
    let body = axum::body::to_bytes(req.into_body(), MAX_HOOK_BYTES).await;
    let hook = body
        .map_err(|e| e.to_string())
        .and_then(|body| serde_json::from_slice::<Hook>(&body).map_err(|e| e.to_string()));
    let hook = match hook {
        Ok(hook) => hook,
        Err(e) => {
            return failure(&Failure::new(
                FileFailure::InvalidInput,
                format!("不是 tusd 的钩子请求：{e}"),
            ));
        }
    };
    match hook.kind.as_str() {
        "pre-create" => axum::Json(pre_create(files, &hook.event).await).into_response(),
        // 不等放完：客户端断了也要放好，网关在最后一个 PATCH 的响应之前也会等它。
        "post-finish" => {
            match hook.event.upload.id.parse::<FileId>() {
                Ok(id) => {
                    let files = files.clone();
                    tokio::spawn(async move {
                        if let Err(e) = files
                            .finish_upload(&id, &Languages::from_header(None))
                            .await
                        {
                            tracing::error!(file = %id, error = %e, "放传完的文件失败");
                        }
                    });
                }
                Err(_) => {
                    tracing::error!(id = hook.event.upload.id, "tusd 传完了一个不是核心发的编号")
                }
            }
            axum::Json(json!({})).into_response()
        }
        other => {
            tracing::warn!(hook = other, "没启用的 tusd 钩子");
            axum::Json(json!({})).into_response()
        }
    }
}
