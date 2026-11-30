//! 按动词包好的请求：JSON 进、JSON 或空出；安装这类只看成败的走 `*_unit`。

use super::exchange::parse;
use super::*;

impl CoreApi {
    pub(crate) async fn get<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<T, PluginProblem> {
        let bytes = self
            .send(Method::GET, self.url(segments, query), None, timeout)
            .await?;
        parse(&bytes)
    }

    /// 发 JSON 请求体，响应是 JSON。
    pub(crate) async fn post<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        body: &impl serde::Serialize,
        timeout: Duration,
    ) -> Result<T, PluginProblem> {
        let body = serde_json::to_vec(body).map_err(|e| PluginProblem {
            reason: PluginFailure::Protocol,
            min_version: None,
            message: l10n!(
                CATALOG,
                language(),
                "plugins-api-invalid-request",
                reason = e.to_string()
            ),
            settings: None,
        })?;
        let bytes = self
            .send(Method::POST, self.url(segments, &[]), Some(body), timeout)
            .await?;
        parse(&bytes)
    }

    /// 发主人选的压缩包，响应是 JSON。核心按内容认格式，这里不用说是哪一种。
    pub(crate) async fn post_archive<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        archive: Vec<u8>,
        timeout: Duration,
    ) -> Result<T, PluginProblem> {
        let bytes = self
            .send_typed(
                Method::POST,
                self.url(segments, &[]),
                Some(archive),
                "application/octet-stream",
                timeout,
            )
            .await?;
        parse(&bytes)
    }

    /// 发 JSON 请求体，响应是 JSON。
    pub(crate) async fn put<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        body: &impl serde::Serialize,
        timeout: Duration,
    ) -> Result<T, PluginProblem> {
        let body = serde_json::to_vec(body).map_err(|e| PluginProblem {
            reason: PluginFailure::Protocol,
            min_version: None,
            message: l10n!(
                CATALOG,
                language(),
                "plugins-api-invalid-request",
                reason = e.to_string()
            ),
            settings: None,
        })?;
        let bytes = self
            .send(Method::PUT, self.url(segments, &[]), Some(body), timeout)
            .await?;
        parse(&bytes)
    }

    /// 没有请求体，响应是 JSON。
    pub(crate) async fn empty<T: DeserializeOwned>(
        &self,
        method: Method,
        segments: &[&str],
        timeout: Duration,
    ) -> Result<T, PluginProblem> {
        let bytes = self
            .send(method, self.url(segments, &[]), None, timeout)
            .await?;
        parse(&bytes)
    }

    /// 只看成败，不解析响应：安装的结果以已安装列表为准，核心比 App 新时响应的形状可以变。
    pub(crate) async fn post_unit(
        &self,
        segments: &[&str],
        body: &impl serde::Serialize,
        timeout: Duration,
    ) -> Result<(), PluginProblem> {
        self.post_raw(segments, body, timeout).await.map(drop)
    }

    pub(crate) async fn post_raw(
        &self,
        segments: &[&str],
        body: &impl serde::Serialize,
        timeout: Duration,
    ) -> Result<Vec<u8>, PluginProblem> {
        let body = serde_json::to_vec(body).map_err(|e| PluginProblem {
            reason: PluginFailure::Protocol,
            min_version: None,
            message: l10n!(
                CATALOG,
                language(),
                "plugins-api-invalid-request",
                reason = e.to_string()
            ),
            settings: None,
        })?;
        self.send(Method::POST, self.url(segments, &[]), Some(body), timeout)
            .await
    }

    /// 发 JSON 请求体，响应是空的。
    pub(crate) async fn put_unit_body(
        &self,
        segments: &[&str],
        body: &impl serde::Serialize,
        timeout: Duration,
    ) -> Result<(), PluginProblem> {
        let body = serde_json::to_vec(body).map_err(|e| PluginProblem {
            reason: PluginFailure::Protocol,
            min_version: None,
            message: l10n!(
                CATALOG,
                language(),
                "plugins-api-invalid-request",
                reason = e.to_string()
            ),
            settings: None,
        })?;
        self.send(Method::PUT, self.url(segments, &[]), Some(body), timeout)
            .await
            .map(drop)
    }

    /// 响应是空的。
    pub(crate) async fn put_unit(
        &self,
        segments: &[&str],
        timeout: Duration,
    ) -> Result<(), PluginProblem> {
        self.send(Method::PUT, self.url(segments, &[]), None, timeout)
            .await
            .map(drop)
    }

    pub(crate) async fn delete(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<(), PluginProblem> {
        self.send(Method::DELETE, self.url(segments, query), None, timeout)
            .await
            .map(drop)
    }
}
