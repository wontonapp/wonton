//! 经网关访问 MCP 总线：按来源地址授权，Agent 用真实的 MCP 客户端（rmcp，Streamable HTTP）列工具、调工具；
//! 主人回答确认只能用已配对设备或主人令牌。总线自己的规则见 `mcp::tests`。
//! 各行为分在同名子模块，共用的夹具留在这里。

use std::fs;
use std::net::SocketAddr;
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;
use std::time::Duration;

use crate::plugin::languages::Languages;
use axum::body::Body;
use http_body_util::BodyExt;
use hyper::header;
use hyper::{Method, StatusCode};
use iroh::SecretKey;
use rmcp::model::{ClientCapabilities, ClientConfig, Implementation};
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{ClientLifecycleMode, ClientServiceExt};
use serde_json::Value;
use tokio::net::TcpListener;
use tower::ServiceExt;

use super::fakes::loopback_tunnel;
use super::tests::{CORE, TOKEN, owner};
use super::{ERROR_HEADER, Gateway, TunnelPeer, router};
use crate::config::{PLUGIN_MCP_HOST, PublicUrls};
use crate::http::HttpClient;
use crate::mcp::test_support::{Cards, Notes, serve_notes};
use crate::mcp::{Bus, Confirmations};
use crate::owner::OwnerStore;
use crate::plugin::docker::Engine;
use crate::plugin::image_worker::ImageWorker;
use crate::plugin::lifecycle::LifecycleConfig;
use crate::plugin::store::Store;
use crate::plugin::{Permission, PluginManager, PluginPackage, PluginStatus};

mod cancellation;
mod gates;
mod permissions;
mod tokens;
mod tools;

pub(super) const NOTES: &str = "name: notes
services:
  mcp:
    image: example/notes
x-wonton:
  spec: '0.4'
  id: app.example.notes
  version: 0.1.0
  kind: app
  title: {zh: 笔记, en: Notes}
  description: {zh: 记笔记, en: Notes}
  mcp: {service: mcp, port: 8080, transport: streamable-http}
  permissions: []
";

pub(super) struct Home {
    pub(super) addr: SocketAddr,
    pub(super) gateway: Arc<Gateway>,
    pub(super) manager: Arc<PluginManager>,
    pub(super) cards: Arc<Cards>,
    /// 确认表：状态变化只改它，测试从这里读卡片。
    pub(super) confirmations: Arc<Confirmations>,
    pub(super) members: Arc<crate::members::Members>,
    pub(super) notes: Notes,
    _dir: tempfile::TempDir,
}

pub(super) const NOTES_ID: &str = "app.example.notes";

/// 核心加上总线；`permissions` 是本机（127.0.0.0/8）冒充的插件网络得到的权限，`None` 时本机不是插件网络。
pub(super) async fn start(permissions: Option<Vec<Permission>>) -> Home {
    let dir = tempfile::tempdir().unwrap();
    let owner_ids = fs::metadata(dir.path()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let public = PublicUrls {
        scheme: "http".into(),
        base_domain: CORE.into(),
        port: addr.port(),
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
        puid: owner_ids.uid(),
        pgid: owner_ids.gid(),
        install_timeout: Duration::from_secs(5),
        owner: "owner".into(),
        profile: profile.clone(),
        gateway_port: addr.port(),
        plugin_slice: None,
        instance: Default::default(),
    };
    let store = Store::open(dir.path().join("plugins")).unwrap();
    let http = HttpClient::new();
    let manager = Arc::new(PluginManager::new(
        Engine::unreachable_for_test(),
        store,
        http.clone(),
        None,
        lifecycle,
        ImageWorker::in_process(),
    ));
    let manifest = PluginPackage::parse(NOTES, &Languages::from_header(Some("zh-Hans")))
        .unwrap()
        .manifest;
    let id = manifest.id.clone();
    manager.register_for_test(manifest, PluginStatus::Running, None);
    let notes = Notes::default();
    manager.mcp_for_test(&id, serve_notes(notes.clone()).await);
    if let Some(permissions) = permissions {
        manager.register_source_for_test("com.example.agent", "127.0.0.0/8", permissions);
    }
    let cards = Arc::new(Cards::default());
    let confirmations = Arc::new(Confirmations::new(cards.clone(), Duration::from_secs(60)));
    let audit = dir.path().join("audit.jsonl");
    let bus = Bus::new(
        manager.clone(),
        confirmations.clone(),
        Arc::new(crate::mcp::audit::Audit::new(audit)),
    );
    let (tunnel, members) = loopback_tunnel(dir.path()).await;
    let gateway = Gateway::new(
        public,
        profile,
        TOKEN.into(),
        members.clone(),
        manager.clone(),
        None,
        http,
        tunnel,
    )
    .with_mcp(Some(bus.endpoint()));
    let gateway = Arc::new(gateway);
    let app = router(gateway.clone());
    tokio::spawn(async move {
        let service = app.into_make_service_with_connect_info::<SocketAddr>();
        axum::serve(listener, service).await.unwrap();
    });
    Home {
        addr,
        gateway,
        manager,
        cards,
        confirmations,
        members,
        notes,
        _dir: dir,
    }
}

impl Home {
    pub(super) fn mcp_url(&self) -> String {
        format!("http://{PLUGIN_MCP_HOST}:{}/mcp", self.addr.port())
    }

    /// 像 Agent 一样连上总线：`mcp.wonton.internal` 解析到网关。
    pub(super) async fn agent(&self) -> RunningService<RoleClient, ClientConfig> {
        self.agent_with(ClientLifecycleMode::Auto {
            preferred_versions: vec![rmcp::model::ProtocolVersion::V_2026_07_28],
            legacy_version: Some(rmcp::model::ProtocolVersion::V_2025_11_25),
        })
        .await
    }

    /// `initialize` 握手的旧协议：有状态的会话。
    pub(super) async fn legacy_agent(&self) -> RunningService<RoleClient, ClientConfig> {
        self.agent_with(ClientLifecycleMode::Initialize).await
    }

    pub(super) async fn agent_with(
        &self,
        lifecycle: ClientLifecycleMode,
    ) -> RunningService<RoleClient, ClientConfig> {
        self.agent_at(self.mcp_url(), lifecycle).await
    }

    /// 对总线的地址发一个 GET（Streamable HTTP 的打开方式）：网关的拒绝在到 rmcp 之前就能看到。
    pub(super) async fn raw_get(&self, url: &str) -> (hyper::StatusCode, String) {
        let response = reqwest::Client::builder()
            .no_proxy()
            .resolve(PLUGIN_MCP_HOST, self.addr)
            .build()
            .unwrap()
            .get(url)
            .header("Accept", "text/event-stream")
            .send()
            .await
            .unwrap();
        let status = hyper::StatusCode::from_u16(response.status().as_u16()).unwrap();
        (status, response.text().await.unwrap_or_default())
    }

    /// 连总线上的一个地址（带不带总线令牌都在调用方手里）。
    pub(super) async fn agent_at(
        &self,
        url: String,
        lifecycle: ClientLifecycleMode,
    ) -> RunningService<RoleClient, ClientConfig> {
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve(PLUGIN_MCP_HOST, self.addr)
            .build()
            .unwrap();
        let config = StreamableHttpClientTransportConfig::with_uri(url);
        let transport = StreamableHttpClientTransport::with_client(http, config);
        let info = ClientConfig::new(
            ClientCapabilities::default(),
            Implementation::new("test-agent", "0"),
        );
        info.serve_with_lifecycle(transport, lifecycle)
            .await
            .unwrap()
    }

    /// 在网关进程内发一个请求；`peer` 是隧道认证过的设备。
    pub(super) async fn send(
        &self,
        path: &str,
        body: &str,
        peer: Option<TunnelPeer>,
        headers: &[(&str, &str)],
    ) -> (StatusCode, Option<String>, Value) {
        let mut request = hyper::Request::builder()
            .method(Method::POST)
            .uri(path)
            .header(header::HOST, format!("{CORE}:{}", self.addr.port()))
            .header(header::CONTENT_TYPE, "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut request = request.body(Body::from(body.to_owned())).unwrap();
        if let Some(peer) = peer {
            request.extensions_mut().insert(peer);
        }
        let response = router(self.gateway.clone()).oneshot(request).await.unwrap();
        let status = response.status();
        let kind = response
            .headers()
            .get(ERROR_HEADER)
            .map(|v| v.to_str().unwrap().to_owned());
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            kind,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    pub(super) async fn pending(&self, headers: &[(&str, &str)]) -> (StatusCode, Value) {
        let mut request = hyper::Request::builder()
            .uri("/_wonton/api/confirmations")
            .header(header::HOST, format!("{CORE}:{}", self.addr.port()));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::empty()).unwrap();
        let response = router(self.gateway.clone()).oneshot(request).await.unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    /// 请求工具策略接口，主人令牌。
    pub(super) async fn policy(
        &self,
        method: Method,
        path: &str,
        bearer: &str,
    ) -> (StatusCode, Value) {
        let request = hyper::Request::builder()
            .method(method)
            .uri(format!("/_wonton/api/plugins/{NOTES_ID}/tool-policy{path}"))
            .header(header::HOST, format!("{CORE}:{}", self.addr.port()))
            .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
            .body(Body::empty())
            .unwrap();
        let response = router(self.gateway.clone()).oneshot(request).await.unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    /// 请求“我来操作”的接口。
    pub(super) async fn takeover(
        &self,
        method: Method,
        peer: Option<TunnelPeer>,
        headers: &[(&str, &str)],
    ) -> (StatusCode, Option<String>) {
        let mut request = hyper::Request::builder()
            .method(method)
            .uri(format!("/_wonton/api/plugins/{NOTES_ID}/takeover"))
            .header(header::HOST, format!("{CORE}:{}", self.addr.port()));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut request = request.body(Body::empty()).unwrap();
        if let Some(peer) = peer {
            request.extensions_mut().insert(peer);
        }
        let response = router(self.gateway.clone()).oneshot(request).await.unwrap();
        let kind = response
            .headers()
            .get(ERROR_HEADER)
            .map(|v| v.to_str().unwrap().to_owned());
        (response.status(), kind)
    }

    pub(super) fn audit(&self) -> Vec<Value> {
        let text = fs::read_to_string(self._dir.path().join("audit.jsonl")).unwrap_or_default();
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    pub(super) fn paired_device(&self) -> TunnelPeer {
        let id = SecretKey::generate().public();
        self.gateway.tunnel.devices.add(id, None).unwrap();
        TunnelPeer(id)
    }
}

pub(super) fn text(result: &rmcp::model::CallToolResult) -> String {
    result
        .content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.clone()))
        .collect()
}
