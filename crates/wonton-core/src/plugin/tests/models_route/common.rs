//! 假网关、凭据脚本、模型网关插件，和一张装好网关的床。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::super::super::fake_docker::FakeDocker;
use super::super::super::manifest::Permission;
use super::super::super::{PluginId, PluginManager, PluginPackage};
use super::super::manager::manager_with;
use super::super::{langs, package};

pub(in super::super) type Keys = Arc<Mutex<BTreeMap<String, String>>>;

#[derive(Clone)]
pub(in super::super) struct RouteReply {
    pub(in super::super) listed: bool,
    pub(in super::super) catalog_status: StatusCode,
    pub(in super::super) status: StatusCode,
    pub(in super::super) body: Value,
    pub(in super::super) catalogs: usize,
    pub(in super::super) completions: usize,
}

impl Default for RouteReply {
    fn default() -> Self {
        Self {
            listed: false,
            catalog_status: StatusCode::OK,
            status: StatusCode::OK,
            body: json!({
                "choices": [{"message": {"role": "assistant", "content": "ok"}, "finish_reason": "stop"}]
            }),
            catalogs: 0,
            completions: 0,
        }
    }
}

pub(in super::super) type RouteState = Arc<Mutex<RouteReply>>;

/// 假网关：`GET /v1/models` 只认签发过的凭据；补全按脚本的状态和正文回答并计数。
pub(in super::super) async fn gateway_with_route(keys: Keys, state: RouteState) -> u16 {
    let completions = state.clone();
    let app = Router::new()
        .route(
            "/v1/models",
            get(move |headers: HeaderMap| {
                let keys = keys.clone();
                let state = state.clone();
                async move {
                    let bearer = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.strip_prefix("Bearer "))
                        .unwrap_or_default()
                        .to_owned();
                    if !keys.lock().unwrap().values().any(|k| *k == bearer) {
                        return (
                            StatusCode::UNAUTHORIZED,
                            r#"{"error":{"message":"unauthorized"}}"#.to_owned(),
                        );
                    }
                    state.lock().unwrap().catalogs += 1;
                    let reply = state.lock().unwrap().clone();
                    if reply.catalog_status != StatusCode::OK {
                        return (reply.catalog_status, String::new());
                    }
                    let data = if reply.listed {
                        json!([{"id": "group/default"}])
                    } else {
                        json!([])
                    };
                    (StatusCode::OK, json!({"data": data}).to_string())
                }
            }),
        )
        .route(
            "/v1/chat/completions",
            post(move |request: axum::Json<Value>| {
                let state = completions.clone();
                async move {
                    assert_eq!(request["model"], "group/default");
                    let reply = {
                        let mut state = state.lock().unwrap();
                        state.completions += 1;
                        state.clone()
                    };
                    (reply.status, axum::Json(reply.body))
                }
            }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    port
}

pub(in super::super) fn provider(port: u16, kind: &str) -> PluginPackage {
    let source = format!(
        "services:\n  magpie:\n    image: magpie\nx-wonton:\n  spec: '0.4'\n  id: system.models\n  version: 1.0.0\n  \
         kind: {kind}\n  title: {{zh: 模型, en: Models}}\n  description: {{zh: 模型, en: Models}}\n  \
         provides:\n    models:\n      service: magpie\n      port: {port}\n      \
         apis: {{openai: /v1, anthropic: /}}\n      default_model: group/default\n      credentials:\n        \
         issue: [sh, /wonton/credentials.sh, issue, '{{name}}']\n        \
         revoke: [sh, /wonton/credentials.sh, revoke, '{{name}}']\n  permissions: []"
    );
    PluginPackage::parse(&source, &langs()).unwrap()
}

/// 一个使用方：唯一的服务拿到模型网关的全部变量。
pub(in super::super) fn consumer() -> String {
    package(
        "  web:\n    image: nginx\n    environment:\n      BASE: ${WONTON_MODEL_BASE_URL}\n      \
         KEY: ${WONTON_MODEL_API_KEY}\n      MODEL: ${WONTON_MODEL_DEFAULT}",
        "  permissions: [models]",
    )
}

pub(in super::super) fn models() -> Vec<Permission> {
    vec!["models".parse().unwrap()]
}

/// magpie 脚本的约定：`issue` 已有同名凭据时不改动，`revoke` 本来没有也算成功。
pub(in super::super) fn credential_script(
    keys: Keys,
) -> impl Fn(&str, &[String], &[u8]) -> (i64, String) + Send + Sync + 'static {
    move |_, cmd, stdin| {
        let mut keys = keys.lock().unwrap();
        let value = String::from_utf8_lossy(stdin).trim().to_owned();
        match cmd {
            [_, _, action, name] if action == "issue" => {
                keys.entry(name.clone()).or_insert(value);
                (0, String::new())
            }
            [_, _, action, name] if action == "revoke" => {
                keys.remove(name);
                (0, String::new())
            }
            _ => (2, "用法不对".to_owned()),
        }
    }
}

pub(in super::super) struct Bed {
    pub(in super::super) docker: FakeDocker,
    pub(in super::super) engine: super::super::super::docker::Engine,
    pub(in super::super) manager: PluginManager,
    pub(in super::super) _dir: tempfile::TempDir,
    _matrix: crate::matrix::fake::Fake,
}

/// 装了模型网关的床；`None` 时不装，用来测没有网关的退回。
pub(in super::super) async fn bed_with(route: Option<RouteState>) -> Bed {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    // 声明 matrix.bot 的插件安装时要连 Matrix。
    let (fake_matrix, cfg) = crate::matrix::fake::start().await;
    let client = crate::matrix::Matrix::connect(
        &cfg,
        &dir.path().join("core"),
        crate::http::HttpClient::new(),
    )
    .await
    .unwrap();
    let manager = manager_with(engine.clone(), &dir).with_matrix(Some(Arc::new(client)));
    if let Some(state) = route {
        let keys = Keys::default();
        docker.on_exec(credential_script(keys.clone()));
        let port = gateway_with_route(keys, state).await;
        manager
            .install_checked(
                provider(port, "system"),
                &[],
                &[],
                false,
                &[],
                Default::default(),
                &langs(),
            )
            .await
            .unwrap();
    }
    Bed {
        docker,
        engine,
        manager,
        _dir: dir,
        _matrix: fake_matrix,
    }
}

pub(in super::super) async fn bed_with_route(state: RouteState) -> Bed {
    bed_with(Some(state)).await
}

impl Bed {
    pub(in super::super) async fn install_consumer(&self) {
        self.manager
            .install(&consumer(), &models(), langs())
            .await
            .unwrap();
    }

    pub(in super::super) fn consumer_id() -> PluginId {
        PluginId::parse("app.test").unwrap()
    }
}
