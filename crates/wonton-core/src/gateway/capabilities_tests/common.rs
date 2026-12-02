//! 各行为子模块共用：能力清单、注册、连接、请求和流式提供方替身。

use super::*;

pub(super) const WAIT: Duration = Duration::from_secs(5);

pub(super) fn manifest(id: &str, declarations: &str) -> crate::plugin::manifest::Manifest {
    PluginPackage::parse(
        &format!(
            "services:\n  api: {{image: example/api}}\nx-wonton:\n  spec: '0.11'\n  id: {id}\n  \
             version: 1.0.0\n  kind: app\n  title: {{en: Test}}\n  description: {{en: Test}}\n  \
             permissions: []\n{declarations}\n"
        ),
        &Languages::from_header(None),
    )
    .unwrap()
    .manifest
}

pub(super) fn register(h: &Harness, capability: &str, declarations: &str) {
    h.manager.register_for_test(
        manifest("app.consumer", declarations),
        PluginStatus::Running,
        None,
    );
    h.manager.register_for_test(
        manifest(
            "app.provider",
            &format!("  provides:\n    {capability}: {{service: api, port: 8080}}"),
        ),
        PluginStatus::Running,
        None,
    );
    h.manager.serving_for_test(&provider(), &["api"]);
}

pub(super) fn provider() -> PluginId {
    PluginId::parse("app.provider").unwrap()
}

pub(super) fn connect(h: &Harness, capability: &str, endpoint: Endpoint) {
    h.manager.capability_route_for_test(
        &PluginId::parse("app.consumer").unwrap(),
        capability,
        &provider(),
        endpoint,
    );
}

pub(super) fn source(h: &Harness) {
    h.manager
        .register_source_for_test("app.consumer", "127.0.0.0/8", Vec::new());
}

pub(super) fn request(h: &Harness, capability: &str, path: &str, body: Body) -> Request {
    Request::builder()
        .method(Method::POST)
        .uri(format!("http://{}{path}", h.addr))
        .header(header::HOST, format!("{capability}.wonton.internal:8080"))
        .header("x-wonton-plugin", "app.spoofed")
        .header(header::AUTHORIZATION, "Bearer consumer-key")
        .body(body)
        .unwrap()
}

pub(super) async fn rejects(h: &Harness, capability: &str, status: StatusCode, kind: &str) {
    let response = h
        .http
        .send(request(h, capability, "/api?key=value", Body::empty()))
        .await
        .unwrap();
    assert_eq!(response.status(), status);
    assert_eq!(response.headers()[super::ERROR_HEADER], kind);
}

#[derive(Debug)]
pub(super) struct Received {
    pub(super) method: Method,
    pub(super) path: String,
    pub(super) caller: Vec<String>,
    pub(super) credential: String,
    pub(super) first: Bytes,
}

pub(super) fn caller_bot(h: &Harness) -> wonton_protocol::BotRef {
    let id = PluginId::parse("app.consumer").unwrap();
    h.manager.bot_for_test(&id, "@consumer:test");
    wonton_protocol::BotRef {
        plugin_id: id.to_string(),
        bot: "default".into(),
    }
}

pub(super) async fn streaming_provider(
    observed: oneshot::Sender<Received>,
    release: oneshot::Receiver<()>,
) -> String {
    let state = Arc::new(Mutex::new(Some((observed, release))));
    let app = Router::new().fallback(move |req: Request| {
        let state = state.clone();
        async move {
            let (observed, release) = state.lock().await.take().unwrap();
            let (parts, mut body) = req.into_parts();
            let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
            observed
                .send(Received {
                    method: parts.method,
                    path: parts.uri.path_and_query().unwrap().as_str().to_owned(),
                    caller: parts
                        .headers
                        .get_all("x-wonton-plugin")
                        .iter()
                        .map(|value| value.to_str().unwrap().to_owned())
                        .collect(),
                    credential: parts.headers[header::AUTHORIZATION]
                        .to_str()
                        .unwrap()
                        .to_owned(),
                    first,
                })
                .unwrap();
            assert_eq!(body.collect().await.unwrap().to_bytes(), "second");
            let first = futures_util::stream::once(async {
                Ok::<_, std::convert::Infallible>(Bytes::from("data: first\n\n"))
            });
            let last = futures_util::stream::once(async move {
                release.await.unwrap();
                Ok(Bytes::from("data: last\n\n"))
            });
            Body::from_stream(futures_util::StreamExt::chain(first, last))
        }
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr.to_string()
}

pub(super) async fn websocket_provider() -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let app = Router::new().fallback(|mut req: Request| async move {
        assert_eq!(
            req.uri().path_and_query().unwrap().as_str(),
            "/socket?channel=a%2Fb"
        );
        assert_eq!(req.headers()["x-wonton-plugin"], "app.consumer");
        assert_eq!(req.headers()[header::AUTHORIZATION], "Bearer consumer-key");
        assert_eq!(req.headers()[header::UPGRADE], "websocket");
        let upgrade = hyper::upgrade::on(&mut req);
        assert_eq!(req.headers()["x-wonton-bot"], "default");
        assert_eq!(req.headers().get_all("x-wonton-bot").iter().count(), 1);
        tokio::spawn(async move {
            let mut socket = hyper_util::rt::TokioIo::new(upgrade.await.unwrap());
            // 客户端发带掩码的文本帧 hi；提供方返回不同的确认帧，不做回显。
            let mut frame = [0; 8];
            socket.read_exact(&mut frame).await.unwrap();
            assert_eq!(frame, [0x81, 0x82, 1, 2, 3, 4, b'i', b'k']);
            socket.write_all(b"\x81\x08accepted").await.unwrap();
        });
        axum::response::Response::builder()
            .status(StatusCode::SWITCHING_PROTOCOLS)
            .header(header::CONNECTION, "upgrade")
            .header(header::UPGRADE, "websocket")
            .header("sec-websocket-accept", "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=")
            .body(Body::empty())
            .unwrap()
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr.to_string()
}
