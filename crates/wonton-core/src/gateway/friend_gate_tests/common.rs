//! 夹具：接假 Tuwunel 的网关和公网入口，登记家人设备、发 Matrix 请求、等管理员卡片。

use std::sync::Arc;

use axum::body::Body;
use hyper::{Method, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::config::PublicUrls;
use crate::gateway::fakes::loopback_tunnel;
use crate::gateway::tests::{CORE, TOKEN, owner};
use crate::http::HttpClient;
use crate::members::MemberRecord;
use crate::plugin::PluginManager;
use crate::plugin::docker::Engine;
use crate::plugin::image_worker::ImageWorker;
use crate::plugin::lifecycle::LifecycleConfig;
use crate::plugin::store::Store;
use crate::roles::Roles;
use crate::share_identity::IdentityVerifier;
use crate::tunnel::Tunnel;
use crate::{friends::Friends, shares::Shares};

pub(super) const MATRIX_HOST: &str = "matrix.wonton.localhost";
pub(super) const KID_TOKEN: &str = "kid-matrix-token";
pub(super) const REMOTE: &str = "@bob:remote.example.org";
pub(super) const LOCAL: &str = "@owner:test";
/// 第二个家外的人：批准一个不该顺带放过他。
pub(super) const OTHER: &str = "@carol:other.example.org";

pub(super) struct Rig {
    pub(super) app: axum::Router,
    /// 公网入口（server_name 的 `Host`）：加好友请求的落地页在这里。
    pub(super) entry: axum::Router,
    pub(super) fake: crate::matrix::fake::Fake,
    pub(super) tunnel: Tunnel,
    pub(super) members: Arc<crate::members::Members>,
    pub(super) roles: Arc<Roles>,
    pub(super) friends: Arc<Friends>,
    pub(super) manager: Arc<crate::plugin::PluginManager>,
    /// 主人设备：好友接口只对经隧道的设备开放，主人设备不带家人用户名。
    pub(super) owner_device: iroh::EndpointId,
    pub(super) _dir: tempfile::TempDir,
}

pub(super) async fn start() -> Rig {
    start_with(std::time::Duration::from_secs(60)).await
}

/// 同 [`start`]，卡片等多久由调用方定（过期用例要短）。
pub(super) async fn start_with(card_ttl: std::time::Duration) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let (fake, config) = crate::matrix::fake::start().await;
    let matrix = crate::matrix::Matrix::connect(&config, dir.path(), HttpClient::new())
        .await
        .unwrap();
    let public = PublicUrls {
        scheme: "http".into(),
        base_domain: CORE.into(),
        port: 18480,
    };
    let profile = crate::owner::OwnerStore::for_test(dir.path(), &owner());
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
        install_timeout: std::time::Duration::from_secs(5),
        owner: "owner".into(),
        profile: profile.clone(),
        gateway_port: 8080,
        plugin_slice: None,
        instance: Default::default(),
    };
    let manager = Arc::new(PluginManager::new(
        Engine::unreachable_for_test(),
        Store::open(dir.path().join("plugins")).unwrap(),
        HttpClient::new(),
        None,
        lifecycle,
        ImageWorker::in_process(),
    ));
    let (tunnel, members) = loopback_tunnel(dir.path()).await;
    let (roles, friends, sharing) = people_stores(dir.path());
    let bus = crate::mcp::Bus::new(
        manager.clone(),
        Arc::new(crate::mcp::Confirmations::new(
            Arc::new(crate::mcp::test_support::Cards::default()),
            card_ttl,
        )),
        Arc::new(crate::mcp::audit::Audit::new(
            dir.path().join("audit.jsonl"),
        )),
    );
    bus.attach_people("wonton-test".to_owned(), members.clone(), roles.clone());
    let gateway = crate::gateway::Gateway::new(
        public,
        profile,
        TOKEN.into(),
        members.clone(),
        manager.clone(),
        None,
        HttpClient::new(),
        tunnel.clone(),
    )
    .with_matrix(Some(Arc::new(matrix)))
    .with_roles(roles.clone())
    .with_friends(Some(friends.clone()))
    .with_sharing(Some(sharing))
    .with_mcp(Some(bus.endpoint()));
    // 设备登录用的 Matrix 访问令牌：假 Tuwunel 的 `whoami` 认它。
    fake.state()
        .tokens
        .insert(KID_TOKEN.into(), ("@kid:test".into(), "kid-device".into()));
    let owner_device = iroh::SecretKey::generate().public();
    tunnel
        .devices
        .add_if(owner_device, None, None, |_| true)
        .unwrap();
    let gateway = Arc::new(gateway);
    Rig {
        app: crate::gateway::router(gateway.clone()),
        entry: crate::gateway::entry_router(gateway),
        fake,
        tunnel,
        members,
        roles,
        friends,
        manager,
        owner_device,
        _dir: dir,
    }
}

/// 角色、好友、分享三个存储；分享的可见范围跟着好友和角色走。
fn people_stores(
    dir: &std::path::Path,
) -> (
    Arc<Roles>,
    Arc<Friends>,
    Arc<crate::gateway::sharing::Sharing>,
) {
    let roles = Arc::new(Roles::open(dir.join("roles.json")).unwrap());
    let friends = Arc::new(Friends::open(dir.join("friends.json")).unwrap());
    let shares =
        Arc::new(Shares::open(dir.join("shares.json"), friends.clone(), roles.clone()).unwrap());
    let identity = Arc::new(IdentityVerifier::new(Arc::new(|_| None)).unwrap());
    let sharing = Arc::new(crate::gateway::sharing::Sharing::new(
        friends.clone(),
        shares,
        identity,
    ));
    (roles, friends, sharing)
}

impl Rig {
    /// 记一个家人并登记他的设备；角色由调用方再换。
    pub(super) fn member_device(&self, username: &str) -> iroh::EndpointId {
        let device = iroh::SecretKey::generate().public();
        self.members
            .invite(MemberRecord::for_test(username))
            .unwrap();
        self.tunnel
            .devices
            .add_if(device, None, Some(username.to_owned()), |_| true)
            .unwrap();
        device
    }

    /// 设备经 `matrix.<base>` 发 Matrix 请求。
    pub(super) async fn matrix(
        &self,
        device: iroh::EndpointId,
        method: Method,
        path: &str,
        token: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut request = hyper::Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, MATRIX_HOST)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        request
            .extensions_mut()
            .insert(crate::gateway::TunnelPeer(device));
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// 等管理员列表里出现一张卡片，返回卡片 ID。
    pub(super) async fn wait_card(&self) -> String {
        for _ in 0..50 {
            let (_, cards) = self
                .owner(Method::GET, "/_wonton/api/confirmations", Value::Null)
                .await;
            let list = cards["confirmations"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if let Some(id) = list.first().and_then(|card| card["id"].as_str()) {
                return id.to_owned();
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        panic!("卡片没有出现");
    }

    pub(super) async fn answer(&self, id: &str, answer: &str) {
        let (status, body) = self
            .owner(
                Method::POST,
                &format!("/_wonton/confirmations/{id}"),
                json!({"answer": answer}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
}
