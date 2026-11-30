//! 各行为子模块共用：带真实网关、隧道和 Bot 记录的家，以及路径小工具。

use super::*;

const BUS_TOKEN: &str = "activity-token";

pub(super) const BOT: &str = "services:
  bot:
    image: example/bot
x-wonton:
  spec: '0.4'
  id: app.activity
  version: 1.0.0
  kind: app
  title: {zh: Bot, en: Bot}
  description: {zh: Bot, en: Bot}
  permissions: [matrix.bot, tools]
";

pub(super) struct Home {
    pub(super) gateway: Arc<Gateway>,
    pub(super) app: Router,
    pub(super) peer: TunnelPeer,
    pub(super) cards: Arc<Cards>,
    pub(super) docker: FakeDocker,
    _entry: TunnelEntry,
    _dir: tempfile::TempDir,
}

impl Home {
    pub(super) async fn start(ttl: Duration) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (docker, engine) = FakeDocker::start().await;
        let (_matrix, cfg) = fake::start().await;
        let http = HttpClient::new();
        let matrix = Arc::new(
            Matrix::connect(&cfg, dir.path(), http.clone())
                .await
                .unwrap(),
        );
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
        let plugins = Arc::new(
            PluginManager::new(
                engine,
                Store::open(dir.path().join("plugins")).unwrap(),
                http.clone(),
                None,
                lifecycle,
                ImageWorker::in_process(),
            )
            .with_matrix(Some(matrix.clone())),
        );
        // 有 Bot 记录的 Agent 必须用带总线令牌的地址；先记一个固定令牌的 Bot，装的时候沿用。
        plugins.bot_records_for_test(
            &PluginId::parse("app.activity").unwrap(),
            &[(
                "default",
                "@activity:test",
                wonton_protocol::BotKeeper::User {
                    username: "owner".to_owned(),
                },
                BUS_TOKEN,
            )],
        );
        plugins
            .install(
                BOT,
                &[Permission::MatrixBot, Permission::Tools],
                Languages::from_header(Some("zh-Hans")),
            )
            .await
            .unwrap();
        let cards = Arc::new(Cards::default());
        let bus = Bus::new(
            plugins.clone(),
            Arc::new(Confirmations::new(cards.clone(), ttl)),
            Arc::new(crate::mcp::audit::Audit::new(
                dir.path().join("audit.jsonl"),
            )),
        );
        let (tunnel, members) = loopback_tunnel(dir.path()).await;
        let peer = TunnelPeer(SecretKey::generate().public());
        tunnel.devices.add(peer.0, None).unwrap();
        let gateway = Arc::new(
            Gateway::new(
                public,
                profile,
                TOKEN.into(),
                members,
                plugins,
                None,
                http,
                tunnel,
            )
            .with_matrix(Some(matrix))
            .with_mcp(Some(bus.endpoint())),
        );
        let app = router(gateway.clone());
        let entry = TunnelEntry::spawn(&gateway.tunnel, app.clone());
        Self {
            gateway,
            app,
            peer,
            cards,
            docker,
            _entry: entry,
            _dir: dir,
        }
    }

    /// 一个已加入的家人 mia 和她的一台设备。
    pub(super) fn family_peer(&self) -> TunnelPeer {
        self.gateway
            .members
            .invite(crate::members::MemberRecord {
                invited_by: None,
                role_id: "family".into(),
                ..crate::members::MemberRecord::for_test("mia")
            })
            .unwrap();
        self.gateway.members.mark_joined("mia").unwrap();
        let peer = TunnelPeer(SecretKey::generate().public());
        self.tunnel()
            .devices
            .add_if(peer.0, None, Some("mia".into()), |_| true)
            .unwrap();
        peer
    }

    pub(super) fn request(
        &self,
        after: Option<u64>,
        peer: Option<TunnelPeer>,
    ) -> hyper::Request<Body> {
        let path = after.map_or_else(
            || BOT_ACTIVITY_PATH.to_owned(),
            |rev| format!("{BOT_ACTIVITY_PATH}?after={rev}"),
        );
        let mut req = hyper::Request::builder()
            .uri(path)
            .header(header::HOST, "wonton.localhost:18480")
            .body(Body::empty())
            .unwrap();
        if let Some(peer) = peer {
            req.extensions_mut().insert(peer);
        }
        req
    }

    pub(super) async fn report(&self, after: Option<u64>) -> BotActivityReport {
        report(
            self.app
                .clone()
                .oneshot(self.request(after, Some(self.peer)))
                .await
                .unwrap(),
        )
        .await
    }

    pub(super) fn tunnel(&self) -> &Tunnel {
        &self.gateway.tunnel
    }

    pub(super) fn ask(&self) -> tokio::task::JoinHandle<axum::response::Response> {
        let app = self.app.clone();
        self.gateway.plugins.register_source_for_test(
            "app.activity",
            "127.0.0.0/8",
            vec![Permission::Tools],
        );
        let mut request = hyper::Request::builder()
            .method("POST")
            .uri(format!("{}/{BUS_TOKEN}", wonton_protocol::AGENT_PERMISSION_PATH))
            .header(header::HOST, "mcp.wonton.internal:8080")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({"tool_call_id": "call-1", "title": "Run a tool", "options": [{"choice_id": "once", "kind": "allow_once", "name": "Allow"}]}).to_string())).unwrap();
        request.extensions_mut().insert(axum::extract::ConnectInfo(
            "127.0.0.1:18080".parse::<std::net::SocketAddr>().unwrap(),
        ));
        tokio::spawn(async move { app.oneshot(request).await.unwrap() })
    }
}

pub(super) async fn report(response: axum::response::Response) -> BotActivityReport {
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

pub(super) fn id() -> PluginId {
    PluginId::parse("app.activity").unwrap()
}

pub(super) fn langs() -> Languages {
    Languages::from_header(Some("zh-Hans"))
}
