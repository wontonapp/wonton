//! 错误要带类别和原话的请求：调用方拿 [`CoreApiError`] 自己分情况，传输失败也在里面。

use super::*;

impl CoreApi {
    pub(crate) async fn put_detailed<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        body: &impl serde::Serialize,
        timeout: Duration,
    ) -> Result<T, CoreApiError> {
        let body = serde_json::to_vec(body)
            .map_err(|error| CoreApiError::Protocol(format!("Cannot encode request: {error}")))?;
        let (status, bytes) = self
            .exchange(
                Method::PUT,
                self.url(segments, &[]),
                Some(body),
                "application/json",
                timeout,
            )
            .await
            .map_err(CoreApiError::Transport)?;
        if status >= 400 {
            return Err(http_error(status, &bytes));
        }
        serde_json::from_slice(&bytes)
            .map_err(|error| CoreApiError::Protocol(format!("Invalid core response: {error}")))
    }

    /// `GET`，响应是原始字节；错误带类别和消息。链接预览的图片用（ADR-0065）。
    pub(crate) async fn get_bytes_detailed(
        &self,
        segments: &[&str],
        timeout: Duration,
    ) -> Result<Vec<u8>, CoreApiError> {
        let (status, bytes) = self
            .exchange(
                Method::GET,
                self.url(segments, &[]),
                None,
                "application/json",
                timeout,
            )
            .await
            .map_err(CoreApiError::Transport)?;
        if status < 400 {
            return Ok(bytes);
        }
        Err(http_error(status, &bytes))
    }

    /// `GET` 但错误带类别和消息：取模型服务商列表要分得清网关没就绪和别的失败，响应本身还是 JSON。
    pub(crate) async fn get_detailed<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<T, CoreApiError> {
        let (status, bytes) = self
            .exchange(
                Method::GET,
                self.url(segments, query),
                None,
                "application/json",
                timeout,
            )
            .await
            .map_err(CoreApiError::Transport)?;
        if status < 400 {
            return serde_json::from_slice(&bytes).map_err(|error| {
                CoreApiError::Protocol(l10n!(
                    CATALOG,
                    language(),
                    "plugins-api-invalid-response",
                    reason = error.to_string()
                ))
            });
        }
        Err(http_error(status, &bytes))
    }

    /// 同 [`Self::delete`]，错误带类别、原话和 `in_use` 的依赖方。
    pub(crate) async fn delete_detailed(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
        body: Option<&impl serde::Serialize>,
        timeout: Duration,
    ) -> Result<(), CoreApiError> {
        let body = body
            .map(serde_json::to_vec)
            .transpose()
            .map_err(|error| CoreApiError::Protocol(error.to_string()))?;
        let (status, bytes) = self
            .exchange(
                Method::DELETE,
                self.url(segments, query),
                body,
                "application/json",
                timeout,
            )
            .await
            .map_err(CoreApiError::Transport)?;
        if status >= 400 {
            return Err(http_error(status, &bytes));
        }
        Ok(())
    }
}
