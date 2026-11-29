//! 各行为子模块共用的 ACME、DNS 上游和整套服务夹具。

use super::*;

#[derive(Default)]
pub(super) struct Upstream {
    pub(super) next: AtomicUsize,
    pub(super) patches: Mutex<Vec<Value>>,
    pub(super) metrics: Mutex<String>,
}

async fn acme_register(State(state): State<Arc<Upstream>>) -> Json<Value> {
    let n = state.next.fetch_add(1, Ordering::SeqCst);
    Json(
        json!({"username":format!("user-{n}"),"password":format!("password-{n}"),"subdomain":format!("uuid-{n}"),"fulldomain":format!("uuid-{n}.auth.homes.test")}),
    )
}

async fn dns_patch(State(state): State<Arc<Upstream>>, Json(value): Json<Value>) -> StatusCode {
    state.patches.lock().await.push(value);
    StatusCode::NO_CONTENT
}

async fn serve(router: Router) -> (String, tokio::task::JoinHandle<()>) {
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let task = tokio::spawn(async move {
        axum::serve(socket, router).await.unwrap();
    });
    (url, task)
}

pub(super) struct Fixture {
    _directory: tempfile::TempDir,
    pub(super) app: Arc<App>,
    pub(super) backend: Arc<Upstream>,
    pub(super) url: String,
    hooks: String,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

impl Fixture {
    pub(super) async fn new() -> Self {
        Self::with_system(None).await
    }

    pub(super) async fn with_system(system: Option<System>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let backend = Arc::new(Upstream::default());
        *backend.metrics.lock().await =
            "# TYPE frp_server_client_counts gauge\nfrp_server_client_counts 0\n".into();
        let upstream = Router::new()
            .route("/register", post(acme_register))
            .route(
                "/api/v1/servers/localhost/zones/homes.test.",
                get(|| async { Json(json!({})) }).patch(dns_patch),
            )
            .route(
                "/metrics",
                get(|State(state): State<Arc<Upstream>>| async move {
                    state.metrics.lock().await.clone()
                }),
            )
            .route(
                "/update",
                post(|| async { Json(json!({"txt":"accepted"})) }),
            )
            .with_state(backend.clone());
        let (upstream_url, task) = serve(upstream).await;
        let config = Config {
            listen: "127.0.0.1:0".into(),
            hook_listen: "127.0.0.1:0".into(),
            state: directory.path().join("state.json"),
            zone: "homes.test".into(),
            relay_ip: "192.0.2.10".parse().unwrap(),
            relay: Relay {
                host: "relay.homes.test".into(),
                port: 443,
                server_name: "relay.homes.test".into(),
            },
            acme_url: "https://names.homes.test/acme".into(),
            acme_internal: upstream_url.clone(),
            pdns_url: upstream_url.clone(),
            pdns_key: "test-key".into(),
            issuer: "pebble.test".into(),
            metrics_url: format!("{upstream_url}/metrics"),
            metrics_user: "metrics".into(),
            metrics_password: "test-password".into(),
            system,
        };
        let store = Store::open(config.state.clone()).unwrap();
        let app = App::new(config, store).unwrap();
        app.poll_metrics().await.unwrap();
        let (url, public) = serve(app.router()).await;
        let (hooks, hook_task) = serve(app.hooks()).await;
        Self {
            _directory: directory,
            app,
            backend,
            url,
            hooks,
            tasks: vec![task, public, hook_task],
        }
    }

    pub(super) async fn invite(&self) -> String {
        admin::execute(&self.app, Command::Invite { valid_seconds: 300 })
            .await
            .unwrap()["invite"]
            .as_str()
            .unwrap()
            .into()
    }

    pub(super) fn signed(
        &self,
        key: &SecretKey,
        method: &str,
        path: &str,
        body: &str,
        nonce: &str,
        timestamp: u64,
    ) -> reqwest::RequestBuilder {
        let timestamp = timestamp.to_string();
        let signature =
            key.sign(canonical(method, path, &timestamp, nonce, body.as_bytes()).as_bytes());
        self.app
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.url))
            .header("X-Wonton-Endpoint", key.public().to_string())
            .header("X-Wonton-Timestamp", timestamp)
            .header("X-Wonton-Nonce", nonce)
            .header("X-Wonton-Signature", hex(&signature.to_bytes()))
            .header("Content-Type", "application/json")
            .body(body.to_owned())
    }

    pub(super) async fn request(
        &self,
        key: &SecretKey,
        method: &str,
        path: &str,
        value: Value,
    ) -> reqwest::Response {
        let body = if method == "GET" || method == "DELETE" {
            String::new()
        } else {
            value.to_string()
        };
        self.signed(
            key,
            method,
            path,
            &body,
            &random_token().unwrap()[..32],
            now(),
        )
        .send()
        .await
        .unwrap()
    }

    pub(super) async fn register(&self, key: &SecretKey, invite: &str) -> Value {
        let response = self
            .request(key, "POST", "/homes", json!({"invite":invite}))
            .await;
        assert_eq!(response.status(), 201);
        response.json().await.unwrap()
    }

    pub(super) async fn hook(&self, op: &str, home: &str, token: &str, extra: Value) -> Value {
        let mut content = if op == "Login" {
            json!({"user":home,"metas":{"token":token}})
        } else {
            json!({"user":{"user":home,"metas":{"token":token}}})
        };
        for (key, value) in extra.as_object().unwrap() {
            content[key] = value.clone();
        }
        self.app
            .client
            .post(format!("{}/frp", self.hooks))
            .json(&json!({"version":"0.1.0","op":op,"content":content}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }
}

pub(super) fn key(byte: u8) -> SecretKey {
    SecretKey::from_bytes(&[byte; 32])
}
