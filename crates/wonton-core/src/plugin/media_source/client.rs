use std::time::Duration;

use axum::body::{Body, Bytes};
use http_body_util::{BodyExt, Limited};
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wonton_protocol::media::{MediaFailureCode, WONTON_USER_HEADER};

use super::super::upstreams::Endpoint;
use super::Reply;
use super::failure::{decode, failure, failure_from, problem, to_json};
use crate::http::HttpClient;

/// 一次调用等多久。上游（Jellyfin 取播放计划要探片源）偶尔慢，比个人数据宽一些。
const CALL_TIMEOUT: Duration = Duration::from_secs(20);

/// 字节转发等响应头多久，和文件代理同一个数（`gateway::proxy` 的 `RESPONSE_HEADER_DEADLINE`）：冷启动的
/// 转码、慢盘收尾都可能超过 JSON 调用的 20 秒。从请求体写完才起算，大分片本身不受它限。
const BYTES_HEADER_DEADLINE: Duration = Duration::from_secs(120);

/// 响应体上限，和 [`HttpClient`] 解析上游 JSON 的上限一致。条目一页、播放计划都远小于它。
pub(super) const MAX_BODY_BYTES: usize = 1 << 20;

/// 一次往返的原样结果。
pub(super) struct Raw {
    pub(super) status: StatusCode,
    pub(super) headers: HeaderMap,
    pub(super) body: Bytes,
}

/// 一个媒体源提供方的客户端，绑一把凭据（按人签，见 [`crate::media::provider`]）。
pub(crate) struct MediaSourceClient {
    endpoint: Endpoint,
    key: String,
    http: HttpClient,
    unix: Option<reqwest::Client>,
}

impl MediaSourceClient {
    pub(crate) fn new(endpoint: Endpoint, key: String, http: HttpClient) -> Reply<Self> {
        let unix = match endpoint.socket() {
            None => None,
            Some(socket) => Some(
                reqwest::Client::builder()
                    .unix_socket(socket.to_path_buf())
                    .no_proxy()
                    .build()
                    .map_err(|e| {
                        failure(
                            MediaFailureCode::PluginUnavailable,
                            format!("unix 套接字的 HTTP 客户端建不起来：{e}"),
                        )
                    })?,
            ),
        };
        Ok(Self {
            endpoint,
            key,
            http,
            unix,
        })
    }

    /// 字节原样转：`path` 带查询串，`headers` 是要带过去的那几个（`Range`、`If-Range`、`Content-Range`……），
    /// 凭据和 `X-Wonton-User` 由这里加。2xx 与 409 原样回（体是流），其余读成失败信封。
    pub(crate) async fn forward(
        &self,
        user: &str,
        method: Method,
        path: &str,
        mut headers: HeaderMap,
        body: Body,
    ) -> Reply<Response<Body>> {
        let url = self.endpoint.url(path);
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {}", self.key)).map_err(|e| {
                failure(MediaFailureCode::Protocol, format!("凭据写不进请求头：{e}"))
            })?,
        );
        headers.insert(
            WONTON_USER_HEADER,
            HeaderValue::from_str(user).map_err(|e| {
                failure(MediaFailureCode::Protocol, format!("用户写不进请求头：{e}"))
            })?,
        );
        let response = match &self.unix {
            None => {
                let mut request = Request::builder()
                    .method(method)
                    .uri(&url)
                    .body(body)
                    .map_err(|e| {
                        failure(MediaFailureCode::Protocol, format!("请求写不出来：{e}"))
                    })?;
                *request.headers_mut() = headers;
                let response = self
                    .http
                    .send_forwarded(request, Some(BYTES_HEADER_DEADLINE))
                    .await
                    .map_err(|e| {
                        failure(
                            MediaFailureCode::PluginUnavailable,
                            format!("连不上媒体源：{e}"),
                        )
                    })?;
                response.map(Body::new)
            }
            Some(client) => {
                // 有体的（续写）在 reqwest 这边分不开“体还在写”和“等响应头”，只给取字节的设期限。
                let bodyless = matches!(method, Method::GET | Method::HEAD);
                let sent = client
                    .request(method, &url)
                    .headers(headers)
                    .body(reqwest::Body::wrap_stream(body.into_data_stream()))
                    .send();
                let sent = if bodyless {
                    tokio::time::timeout(BYTES_HEADER_DEADLINE, sent)
                        .await
                        .map_err(|_| {
                            failure(
                                MediaFailureCode::PluginUnavailable,
                                format!("媒体源 {} 秒没回响应头", BYTES_HEADER_DEADLINE.as_secs()),
                            )
                        })?
                } else {
                    sent.await
                };
                let response = sent.map_err(|e| {
                    failure(
                        MediaFailureCode::PluginUnavailable,
                        format!("unix 套接字请求失败：{}", crate::http::error_chain(&e)),
                    )
                })?;
                let mut built = Response::builder().status(response.status());
                if let Some(target) = built.headers_mut() {
                    *target = response.headers().clone();
                }
                built
                    .body(Body::from_stream(response.bytes_stream()))
                    .map_err(|e| {
                        failure(MediaFailureCode::Protocol, format!("响应拼不起来：{e}"))
                    })?
            }
        };
        let (mut parts, body) = response.into_parts();
        for name in [
            header::CONNECTION,
            header::TRANSFER_ENCODING,
            header::TRAILER,
            header::UPGRADE,
        ] {
            parts.headers.remove(name);
        }
        parts.headers.remove("keep-alive");
        let response = Response::from_parts(parts, body);
        let status = response.status();
        // 304（条件请求命中）、416（范围越界）是 HTTP 自己的回答，原样回给播放器和图片加载器，不算失败。
        if status.is_success()
            || matches!(
                status,
                StatusCode::CONFLICT | StatusCode::NOT_MODIFIED | StatusCode::RANGE_NOT_SATISFIABLE
            )
        {
            return Ok(response);
        }
        let headers = response.headers().clone();
        let body = Limited::new(response.into_body(), MAX_BODY_BYTES)
            .collect()
            .await
            .map(|collected| collected.to_bytes())
            .unwrap_or_default();
        Err(failure_from(status, &headers, &body))
    }

    pub(super) async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        user: &str,
        body: Option<&impl Serialize>,
    ) -> Reply<T> {
        let body = body.map(to_json).transpose()?;
        let raw = self.exchange(method, path, user, body).await?;
        decode(&raw)
    }

    /// 成功不要响应体的调用（204 或者随便什么 2xx）。
    pub(super) async fn empty(
        &self,
        method: Method,
        path: &str,
        user: &str,
        body: &impl Serialize,
    ) -> Reply<()> {
        let raw = self
            .exchange(method, path, user, Some(to_json(body)?))
            .await?;
        if raw.status.is_success() {
            return Ok(());
        }
        Err(problem(&raw))
    }

    pub(super) async fn exchange(
        &self,
        method: Method,
        path: &str,
        user: &str,
        body: Option<Vec<u8>>,
    ) -> Reply<Raw> {
        let url = self.endpoint.url(path);
        match &self.unix {
            None => self.tcp(method, &url, user, body).await,
            Some(client) => self.unix(client, method, &url, user, body).await,
        }
    }

    async fn tcp(
        &self,
        method: Method,
        url: &str,
        user: &str,
        body: Option<Vec<u8>>,
    ) -> Reply<Raw> {
        let mut builder = Request::builder()
            .method(method)
            .uri(url)
            .header(header::ACCEPT, "application/json")
            .header(header::AUTHORIZATION, format!("Bearer {}", self.key))
            .header(WONTON_USER_HEADER, user);
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        let request = builder
            .body(Body::from(body.unwrap_or_default()))
            .map_err(|e| failure(MediaFailureCode::Protocol, format!("请求写不出来：{e}")))?;
        let exchange = async {
            let response = self.http.send(request).await.map_err(|e| {
                failure(
                    MediaFailureCode::PluginUnavailable,
                    format!("连不上媒体源：{e}"),
                )
            })?;
            let status = response.status();
            let headers = response.headers().clone();
            let body = Limited::new(response.into_body(), MAX_BODY_BYTES)
                .collect()
                .await
                .map_err(|e| {
                    failure(
                        MediaFailureCode::PluginUnavailable,
                        format!("媒体源的响应没读完：{e}"),
                    )
                })?
                .to_bytes();
            Ok(Raw {
                status,
                headers,
                body,
            })
        };
        tokio::time::timeout(CALL_TIMEOUT, exchange)
            .await
            .unwrap_or_else(|_| {
                Err(failure(
                    MediaFailureCode::PluginUnavailable,
                    format!("媒体源 {} 秒没回话", CALL_TIMEOUT.as_secs()),
                ))
            })
    }

    async fn unix(
        &self,
        client: &reqwest::Client,
        method: Method,
        url: &str,
        user: &str,
        body: Option<Vec<u8>>,
    ) -> Reply<Raw> {
        let mut request = client
            .request(method, url)
            .header(header::ACCEPT.as_str(), "application/json")
            .header(
                header::AUTHORIZATION.as_str(),
                format!("Bearer {}", self.key),
            )
            .header(WONTON_USER_HEADER, user)
            .timeout(CALL_TIMEOUT);
        if let Some(body) = body {
            request = request
                .header(header::CONTENT_TYPE.as_str(), "application/json")
                .body(body);
        }
        let response = request.send().await.map_err(|e| {
            failure(
                MediaFailureCode::PluginUnavailable,
                format!("unix 套接字请求失败：{}", crate::http::error_chain(&e)),
            )
        })?;
        let status = response.status();
        let headers = response.headers().clone();
        if response
            .content_length()
            .is_some_and(|len| len > MAX_BODY_BYTES as u64)
        {
            return Err(failure(
                MediaFailureCode::Protocol,
                format!("媒体源的响应超过 {MAX_BODY_BYTES} 字节"),
            ));
        }
        let body = response.bytes().await.map_err(|e| {
            failure(
                MediaFailureCode::PluginUnavailable,
                format!("媒体源的响应没读完：{e}"),
            )
        })?;
        Ok(Raw {
            status,
            headers,
            body,
        })
    }
}
