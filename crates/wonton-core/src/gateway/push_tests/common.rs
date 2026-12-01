//! 各行为子模块共用：带真实网关、隧道和推送服务的家，以及推送的固定数据。

use super::*;

/// RFC 8291 附录 A 里设备的公钥和认证密钥。
pub(super) const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
pub(super) const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
pub(super) const PUSH_HOST: &str = "push.wonton.internal";
/// 假的 Tuwunel 在 127.0.0.1 上，它发来的请求的 TCP 来源。
pub(super) const TUWUNEL: &str = "127.0.0.1:41000";

pub(super) struct Home {
    pub(super) app: Router,
    pub(super) push_app: Router,
    pub(super) tunnel: Tunnel,
    pub(super) plugins: Arc<PluginManager>,
    pub(super) push: Arc<Push>,
    /// 一台已登记的设备。
    pub(super) phone: EndpointId,
    _dir: tempfile::TempDir,
}

impl Home {
    /// 核心接着假的 Tuwunel（`crate::matrix::fake`），它在 127.0.0.1 上：从 127.0.0.1 来的请求就是 Tuwunel 发的。
    pub(super) async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (fake, config) = crate::matrix::fake::start().await;
        fake.state().tokens.insert(
            "bot-token".to_owned(),
            ("@hermes:test".to_owned(), "bot-device".to_owned()),
        );
        let matrix = Matrix::connect(&config, dir.path(), HttpClient::new())
            .await
            .unwrap();
        let public = PublicUrls {
            scheme: "http".into(),
            base_domain: CORE.into(),
            port: 18480,
        };
        let profile = OwnerStore::for_test(dir.path(), &owner());
        let lifecycle = LifecycleConfig {
            public: public.clone(),
            data_dir: dir.path().to_owned(),
            apps_dir: dir.path().join("apps"),
            shares_dir: dir.path().join("shares"),
            relay_dir: dir.path().join("relay"),
            core_container: None,
            tz: "UTC".into(),
            puid: 1000,
            pgid: 1000,
            install_timeout: Duration::from_secs(5),
            owner: "owner".into(),
            profile: profile.clone(),
            gateway_port: 8080,
            plugin_slice: None,
            instance: Default::default(),
        };
        let http = HttpClient::new();
        let plugins = Arc::new(PluginManager::new(
            Engine::unreachable_for_test(),
            Store::open(dir.path().join("plugins")).unwrap(),
            http.clone(),
            None,
            lifecycle,
            ImageWorker::in_process(),
        ));
        let (tunnel, members) = loopback_tunnel(dir.path()).await;
        let phone = SecretKey::generate().public();
        tunnel.devices.add(phone, None).unwrap();
        let push = Arc::new(
            Push::open(
                dir.path().join("push.json"),
                tunnel.devices.clone(),
                tunnel.endpoint.id(),
                None,
            )
            .unwrap(),
        );
        let gateway = Gateway::new(
            public,
            profile,
            TOKEN.into(),
            members,
            plugins.clone(),
            None,
            http,
            tunnel.clone(),
        )
        .with_matrix(Some(Arc::new(matrix)))
        .with_push(Some(push.clone()));
        let gateway = Arc::new(gateway);
        Self {
            push_app: crate::gateway::push_router(gateway.clone()),
            app: router(gateway),
            tunnel,
            plugins,
            push,
            phone,
            _dir: dir,
        }
    }

    /// 发一个请求：`peer` 是隧道认出的设备，`from` 是 TCP 来源地址（局域网或插件网络）。
    pub(super) async fn send(
        &self,
        method: Method,
        host: &str,
        path: &str,
        peer: Option<EndpointId>,
        from: &str,
        body: Value,
    ) -> (StatusCode, HeaderMap, Value) {
        self.send_raw(method, host, path, peer, from, body.to_string())
            .await
    }

    /// 同 [`Self::send`]，请求体原样发出（比如有重复的键）。
    pub(super) async fn send_raw(
        &self,
        method: Method,
        host: &str,
        path: &str,
        peer: Option<EndpointId>,
        from: &str,
        body: String,
    ) -> (StatusCode, HeaderMap, Value) {
        let mut request = hyper::Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, host)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::CONTENT_LENGTH, body.len())
            .header(header::AUTHORIZATION, "Bearer bot-token")
            .body(Body::from(body))
            .unwrap();
        let from: SocketAddr = from.parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(from));
        if let Some(id) = peer {
            request.extensions_mut().insert(TunnelPeer(id));
        }
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, headers, body)
    }

    pub(super) async fn register(
        &self,
        peer: Option<EndpointId>,
    ) -> (StatusCode, HeaderMap, Value) {
        let subscription = json!({
            "endpoint": "https://ntfy.example/upWonton123?up=1",
            "keys": {"p256dh": P256DH, "auth": AUTH},
        });
        self.send(
            Method::PUT,
            CORE,
            "/_wonton/push/registration",
            peer,
            "127.0.0.1:50000",
            subscription,
        )
        .await
    }

    /// Tuwunel 发来的通知：TCP 来源是它在核心网络里的地址。
    pub(super) async fn notify(
        &self,
        from: &str,
        peer: Option<EndpointId>,
        pushkey: &str,
    ) -> (StatusCode, Value) {
        let notification = json!({"notification": {
            "counts": {"unread": 1},
            "devices": [{"app_id": "app.wonton.android", "pushkey": pushkey}],
        }});
        let (status, _, body) = self
            .send(
                Method::POST,
                PUSH_HOST,
                "/_matrix/push/v1/notify",
                peer,
                from,
                notification,
            )
            .await;
        (status, body)
    }
}

pub(super) fn error_kind(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-wonton-error")
        .and_then(|value| value.to_str().ok())
}

/// pusher 的注册请求（ruma 的 `set_pusher` 的请求体）。
pub(super) fn pusher(kind: Value, url: &str) -> Value {
    json!({
        "kind": kind, "app_id": "app.wonton", "pushkey": "k", "app_display_name": "Wonton",
        "device_display_name": "手机", "lang": "zh-CN", "data": {"url": url},
    })
}
