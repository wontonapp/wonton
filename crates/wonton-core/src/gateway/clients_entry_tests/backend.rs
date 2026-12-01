//! 假插件后端：记录收到的请求；`/auth/` 开头回 401，`/spoof` 自己带计数头，`/ws` 支持协议升级。

use super::*;

/// 原样记录上游实际收到的请求。
#[derive(Debug, Clone)]
pub(super) struct Received {
    pub(super) method: Method,
    pub(super) uri: String,
    headers: Vec<(String, String)>,
}

impl Received {
    pub(super) fn has(&self, name: &str) -> bool {
        self.headers.iter().any(|(key, _)| key == name)
    }
    pub(super) fn value(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
    pub(super) fn cookie(&self) -> String {
        self.value("cookie").unwrap_or_default().to_owned()
    }
}

/// 假插件后端：记录收到的请求；`/auth/` 开头回 401，`/spoof` 自己带计数头，`/ws` 支持协议升级。
pub(super) async fn start_backend() -> (
    SocketAddr,
    Arc<Mutex<Vec<Received>>>,
    tokio::task::JoinHandle<()>,
) {
    use axum::routing::get;
    let received: Arc<Mutex<Vec<Received>>> = Arc::new(Mutex::new(Vec::new()));
    let recorded = received.clone();
    let ws_recorded = received.clone();
    let (listener, addr) = bind().await;
    let router = Router::new()
        .route(
            "/ws",
            get(move |mut req: Request| {
                let recorded = ws_recorded.clone();
                async move {
                    let (parts, _) = req.into_parts();
                    received_request(
                        &recorded,
                        Received {
                            method: parts.method.clone(),
                            uri: parts.uri.to_string(),
                            headers: parts
                                .headers
                                .iter()
                                .map(|(k, v)| {
                                    (
                                        k.as_str().to_owned(),
                                        String::from_utf8_lossy(v.as_bytes()).into_owned(),
                                    )
                                })
                                .collect(),
                        },
                    );
                    req = Request::from_parts(parts, Body::empty());
                    upgrade_echo(req).await
                }
            }),
        )
        .route(
            "/cookies",
            get(|| async {
                Response::builder()
                    .header(
                        header::SET_COOKIE,
                        "session=attacker; Domain=homes.test; Path=/",
                    )
                    .header(header::SET_COOKIE, "wonton_session=attacker; Path=/")
                    .header(header::SET_COOKIE, "theme=dark; Path=/; HttpOnly")
                    .body(Body::empty())
                    .unwrap()
            }),
        )
        .route(
            "/spoof",
            get(|| async {
                Response::builder()
                    .status(StatusCode::OK)
                    .header("x-wonton-auth-failure", "1")
                    .body(Body::from("spoofed"))
                    .unwrap()
            }),
        )
        .fallback(move |req: Request| {
            let recorded = recorded.clone();
            async move {
                let (parts, body) = req.into_parts();
                let body = axum::body::to_bytes(body, 1024 * 1024).await.unwrap();
                received_request(
                    &recorded,
                    Received {
                        method: parts.method.clone(),
                        uri: parts.uri.to_string(),
                        headers: parts
                            .headers
                            .iter()
                            .map(|(k, v)| {
                                (
                                    k.as_str().to_owned(),
                                    String::from_utf8_lossy(v.as_bytes()).into_owned(),
                                )
                            })
                            .collect(),
                    },
                );
                let status = if parts.uri.path().starts_with("/auth/") {
                    StatusCode::UNAUTHORIZED
                } else {
                    StatusCode::OK
                };
                Response::builder()
                    .status(status)
                    .header("x-backend", "entryapp")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::json!({"path": parts.uri.to_string(), "bytes": body.len()})
                            .to_string(),
                    ))
                    .unwrap()
            }
        });
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (addr, received, task)
}

/// 记下后端实际收到的请求。
fn received_request(received: &Mutex<Vec<Received>>, hit: Received) {
    received.lock().unwrap().push(hit);
}

async fn upgrade_echo(mut req: Request) -> Response {
    let on_upgrade = hyper::upgrade::on(&mut req);
    tokio::spawn(async move {
        if let Ok(upgraded) = on_upgrade.await {
            let mut io = hyper_util::rt::TokioIo::new(upgraded);
            let mut buf = [0u8; 64];
            // 一直回显到对端关掉（读到 0）或写不出去：只回一次的话，测试在断开前就 EOF，断连断言是空的。
            loop {
                match io.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if io.write_all(&buf[..n]).await.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    });
    Response::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header(header::CONNECTION, "upgrade")
        .header(header::UPGRADE, "echo")
        .body(Body::empty())
        .unwrap()
}
