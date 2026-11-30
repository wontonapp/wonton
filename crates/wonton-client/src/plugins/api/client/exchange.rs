//! 发请求的底层：拼地址、带语言和请求体、把传输失败和错误体变成 [`PluginProblem`]。

use super::*;

impl CoreApi {
    /// `/_wonton/api/<segments…>?<query…>`：片段和参数都做转义，插件 ID 和来源里的字符不会改变路径。
    pub(crate) fn url(&self, segments: &[&str], query: &[(&str, &str)]) -> Url {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .expect("home server URL is http")
            .clear()
            .extend(["_wonton", "api"])
            .extend(segments);
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        url
    }

    /// 发一次请求，回状态码、`X-Wonton-Error` 类别（没有为空）和响应体。成员接口自己按类别分错误，
    /// 不套用插件的分类。传输失败仍然是 [`PluginProblem`]，由调用方转成自己的类别。
    pub(crate) async fn exchange_detail(
        &self,
        method: Method,
        url: Url,
        body: Option<Vec<u8>>,
        content_type: &str,
        timeout: Duration,
    ) -> Result<(u16, Option<String>, Vec<u8>), PluginProblem> {
        let mut request = self.client.request(method, url).timeout(timeout);
        if !self.languages.is_empty() {
            request = request.header(ACCEPT_LANGUAGE, &self.languages);
        }
        if let Some(body) = body {
            request = request.header(CONTENT_TYPE, content_type).body(body);
        }
        let response = request.send().await.map_err(|e| transport(&e, timeout))?;
        let status = response.status().as_u16();
        let kind = response
            .headers()
            .get("x-wonton-error")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let bytes = response.bytes().await.map_err(|e| transport(&e, timeout))?;
        Ok((status, kind, bytes.to_vec()))
    }

    pub(crate) async fn exchange(
        &self,
        method: Method,
        url: Url,
        body: Option<Vec<u8>>,
        content_type: &str,
        timeout: Duration,
    ) -> Result<(u16, Vec<u8>), PluginProblem> {
        let (status, _, bytes) = self
            .exchange_detail(method, url, body, content_type, timeout)
            .await?;
        Ok((status, bytes))
    }

    pub(super) async fn send(
        &self,
        method: Method,
        url: Url,
        body: Option<Vec<u8>>,
        timeout: Duration,
    ) -> Result<Vec<u8>, PluginProblem> {
        self.send_typed(method, url, body, "application/json", timeout)
            .await
    }

    pub(super) async fn send_typed(
        &self,
        method: Method,
        url: Url,
        body: Option<Vec<u8>>,
        content_type: &str,
        timeout: Duration,
    ) -> Result<Vec<u8>, PluginProblem> {
        let path = url.path().to_owned();
        let (status, bytes) = self
            .exchange(method, url, body, content_type, timeout)
            .await?;
        if status >= 400 {
            return Err(self.problem(status, &bytes, &path).await);
        }
        Ok(bytes)
    }

    /// 失败原因：接口在表里、服务器又比要的版本旧时归“服务器太旧”，否则按原来的类别。
    async fn problem(&self, status: u16, body: &[u8], path: &str) -> PluginProblem {
        let minimum = (status == 404)
            .then(|| minimum_server_version(path))
            .flatten();
        let version = match minimum {
            Some(_) => self.version.get(self).await,
            None => None,
        };
        core_error(status, body, minimum, version.as_deref())
    }
}

pub(super) fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, PluginProblem> {
    serde_json::from_slice(bytes).map_err(|e| PluginProblem {
        reason: PluginFailure::Protocol,
        min_version: None,
        message: l10n!(
            CATALOG,
            language(),
            "plugins-api-invalid-response",
            reason = e.to_string()
        ),
        settings: None,
    })
}

/// 原文只进日志：主人看到的是下一步怎么办，连接的情况由 `HomeViewModel` 说（ADR-0032）。
fn transport(error: &reqwest::Error, timeout: Duration) -> PluginProblem {
    if error.is_timeout() {
        tracing::info!("no response within {} seconds", timeout.as_secs());
    } else {
        tracing::info!("request failed: {error}");
    }
    not_connected()
}
