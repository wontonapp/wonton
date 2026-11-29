//! 各行为子模块共用的夹具：进程内网关接着假的 Tuwunel、两个 Bot 和一台经隧道接入的设备，时钟是注入的。

use super::*;

#[path = "common/access.rs"]
mod access;
#[path = "common/bots.rs"]
mod bots;
#[path = "common/request.rs"]
mod request;

use bots::*;

pub(in crate::gateway) const MATRIX_HOST: &str = "matrix.wonton.localhost";
pub(in crate::gateway) const BOT_HOST: &str = "matrix.wonton.internal";
/// 插件网络里的来源：注册成有 `matrix.bot` 权限的插件。
pub(in crate::gateway) const BOT: &str = "172.30.1.5:40000";
pub(in crate::gateway) const BOT_TOKEN: &str = "bot-token";
/// 另一个插件的 Bot：跳数只数不同 Bot 之间的来回。
pub(in crate::gateway) const OTHER: &str = "172.30.2.5:40000";
pub(in crate::gateway) const OTHER_TOKEN: &str = "other-token";
pub(in crate::gateway) const DEVICE_TOKEN: &str = "device-token";
pub(in crate::gateway) const ROOM: &str = "!r:test";

pub(in crate::gateway) struct Home {
    pub(in crate::gateway) app: Router,
    pub(in crate::gateway) fake: crate::matrix::fake::Fake,
    /// 主人收到的确认卡片。
    pub(in crate::gateway) cards: Arc<Cards>,
    pub(in crate::gateway) bus: Arc<Bus>,
    pub(in crate::gateway) plugins: Arc<PluginManager>,
    pub(in crate::gateway) clock: Arc<AtomicU64>,
    pub(in crate::gateway) phone: EndpointId,
    pub(in crate::gateway) tunnel: Tunnel,
    pub(in crate::gateway) members: Arc<crate::members::Members>,
    _dir: tempfile::TempDir,
}

impl Home {
    /// 核心接着假的 Tuwunel 和总线；两个插件各有一个 Bot、带 `matrix.bot` 权限，都归主人；一台设备经隧道接入。
    pub(in crate::gateway) async fn start(limits: SendLimits) -> Self {
        let owner = BotKeeper::User {
            username: "owner".to_owned(),
        };
        Self::with_keeper(limits, owner).await
    }

    /// 同 [`Self::start`]，`claw` 归 `other_keeper`。
    pub(in crate::gateway) async fn with_keeper(
        limits: SendLimits,
        other_keeper: BotKeeper,
    ) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (fake, config) = crate::matrix::fake::start().await;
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
            install_timeout: std::time::Duration::from_secs(5),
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
        register_bots(&plugins, other_keeper);
        let (tunnel, members) = loopback_tunnel(dir.path()).await;
        let phone = SecretKey::generate().public();
        tunnel.devices.add(phone, None).unwrap();
        // Bot 和设备的访问令牌：假 Tuwunel 的 `whoami` 认它们。
        fake.state().tokens.insert(
            BOT_TOKEN.into(),
            ("@hermes:test".into(), "bot-device".into()),
        );
        fake.state().tokens.insert(
            OTHER_TOKEN.into(),
            ("@claw:test".into(), "claw-device".into()),
        );
        fake.state().tokens.insert(
            DEVICE_TOKEN.into(),
            ("@owner:test".into(), "phone-device".into()),
        );
        let clock = Arc::new(AtomicU64::new(1_000));
        let now: Clock = {
            let clock = clock.clone();
            Arc::new(move || clock.load(Ordering::Relaxed))
        };
        let limiter = Arc::new(SendLimiter::with_clock(limits, now));
        let cards = Arc::new(Cards::default());
        let bus = Bus::new(
            plugins.clone(),
            Arc::new(Confirmations::new(cards.clone(), Duration::from_secs(60))),
            Arc::new(Audit::new(dir.path().join("audit.jsonl"))),
        );
        let gateway = Gateway::new(
            public,
            profile,
            TOKEN.into(),
            members.clone(),
            plugins.clone(),
            None,
            http,
            tunnel.clone(),
        )
        .with_matrix(Some(Arc::new(matrix)))
        .with_send_limiter(limiter)
        .with_mcp(Some(bus.endpoint()));
        Self {
            app: router(Arc::new(gateway)),
            fake,
            cards,
            bus,
            plugins,
            clock,
            phone,
            tunnel,
            members,
            _dir: dir,
        }
    }

    pub(in crate::gateway) fn tick(&self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::Relaxed);
    }

    /// 建一个两个 Bot 和人都在的房间，省得上游把消息拒在门外。
    pub(in crate::gateway) fn seed_room(&self, room: &str) {
        self.fake.state().rooms.insert(
            room.to_owned(),
            Room {
                members: BTreeSet::from([
                    "@hermes:test".to_owned(),
                    "@claw:test".to_owned(),
                    "@owner:test".to_owned(),
                ]),
                ..Room::default()
            },
        );
    }
}
