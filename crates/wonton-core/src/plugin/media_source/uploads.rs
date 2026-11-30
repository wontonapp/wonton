use axum::body::Body;
use http_body_util::{BodyExt, Limited};
use hyper::header::{HeaderMap, HeaderValue};
use hyper::{Method, StatusCode};
use wonton_protocol::media::uploads::{
    ExistingItem, PATH_UPLOADS_CHECK, UPLOAD_CHECK_MAX, UPLOAD_OFFSET_HEADER, UploadCheck,
    UploadCheckResult, UploadFinished, UploadOffset, UploadStart, UploadStarted,
    upload_finish_path, upload_path,
};
use wonton_protocol::media::{MediaFailureCode, PATH_UPLOADS};

use super::client::{MAX_BODY_BYTES, MediaSourceClient};
use super::failure::{failure, problem, snippet};
use super::{PatchOutcome, Reply};

impl MediaSourceClient {
    pub(crate) async fn start_upload(
        &self,
        user: &str,
        start: &UploadStart,
    ) -> Reply<UploadStarted> {
        self.json(Method::POST, PATH_UPLOADS, user, Some(start))
            .await
    }

    /// 这些校验和里哪些已在这个人的库里（ADR-0113 第 9 节的去重）。超过单次上限的分批问，回包合在一起。
    #[allow(dead_code)] // 建备份任务前问去重（M18 的执行层）接上之前没有调用点。
    pub(crate) async fn check_uploads(
        &self,
        user: &str,
        checksums: &[String],
    ) -> Reply<Vec<ExistingItem>> {
        let mut existing = Vec::new();
        for batch in checksums.chunks(UPLOAD_CHECK_MAX) {
            let check = UploadCheck {
                checksums: batch.to_vec(),
            };
            let result: UploadCheckResult = self
                .json(Method::POST, PATH_UPLOADS_CHECK, user, Some(&check))
                .await?;
            existing.extend(result.existing);
        }
        Ok(existing)
    }

    /// 查断点；提供方不认这个上传号（404）时是 `None`，调用方重开一个。
    pub(crate) async fn upload_offset(&self, user: &str, upload_id: &str) -> Reply<Option<u64>> {
        let raw = self
            .exchange(Method::HEAD, &upload_path(upload_id), user, None)
            .await?;
        if raw.status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !raw.status.is_success() {
            return Err(problem(&raw));
        }
        raw.headers
            .get(UPLOAD_OFFSET_HEADER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse().ok())
            .map(Some)
            .ok_or_else(|| {
                failure(
                    MediaFailureCode::Protocol,
                    format!("HEAD 的响应没有合法的 {UPLOAD_OFFSET_HEADER}"),
                )
            })
    }

    pub(crate) async fn finish_upload(&self, user: &str, upload_id: &str) -> Reply<UploadFinished> {
        self.json(
            Method::POST,
            &upload_finish_path(upload_id),
            user,
            None::<&()>,
        )
        .await
    }

    // 取消任务时放弃上传、队列推给提供方、片段路由这三处接上之前没有调用点。
    #[allow(dead_code)]
    /// 放弃一个上传；提供方说已经没有了（404）也算放弃成了。
    pub(crate) async fn abort_upload(&self, user: &str, upload_id: &str) -> Reply<()> {
        let raw = self
            .exchange(Method::DELETE, &upload_path(upload_id), user, None)
            .await?;
        if raw.status.is_success() || raw.status == StatusCode::NOT_FOUND {
            return Ok(());
        }
        Err(problem(&raw))
    }

    /// 续写一项：请求体流式转过去，带 `Content-Range` 和从哪儿续的 `Upload-Offset`（tus 的写法，提供方按它
    /// 判断对不对得上）。提供方回 200 或 409，体里都是当前偏移。
    pub(crate) async fn patch_upload(
        &self,
        user: &str,
        upload_id: &str,
        at: u64,
        mut headers: HeaderMap,
        body: Body,
    ) -> Reply<PatchOutcome> {
        headers.insert(UPLOAD_OFFSET_HEADER, HeaderValue::from(at));
        let response = self
            .forward(user, Method::PATCH, &upload_path(upload_id), headers, body)
            .await;
        let response = response?;
        let status = response.status();
        let bytes = Limited::new(response.into_body(), MAX_BODY_BYTES)
            .collect()
            .await
            .map_err(|e| {
                failure(
                    MediaFailureCode::PluginUnavailable,
                    format!("媒体源的响应没读完：{e}"),
                )
            })?
            .to_bytes();
        let offset: UploadOffset = serde_json::from_slice(&bytes).map_err(|e| {
            failure(
                MediaFailureCode::Protocol,
                format!("续写的响应不是当前偏移：{e}：{}", snippet(&bytes)),
            )
        })?;
        Ok(PatchOutcome {
            conflict: status == StatusCode::CONFLICT,
            offset: offset.upload_offset,
        })
    }
}
