//! 各行为子模块共用：不出网的通道和邀请、记下推送和回执的效果替身、带真实 Bot 记录的家，以及路径小工具。

use super::*;

pub(in crate::gateway) struct Offline;

impl PeerLink for Offline {
    fn reach(&self, _server: &str) -> PeerReach {
        PeerReach::Paired(PeerStatus::Offline)
    }
    fn send(&self, _: &str, _: ContactEvent) -> BoxFuture<'_, Result<(), ContactFailure>> {
        unreachable!("测试里不发跨机事件")
    }
}

impl PersonInvites for Offline {
    fn invite<'a>(
        &'a self,
        _: &'a LocalBot,
        _: &'a str,
    ) -> BoxFuture<'a, Result<InviteOutcome, ContactFailure>> {
        unreachable!("测试里不发邀请")
    }
    fn state<'a>(
        &'a self,
        _: &'a LocalBot,
        _: &'a str,
        _: &'a str,
    ) -> BoxFuture<'a, Result<InviteeState, ContactFailure>> {
        unreachable!("测试里没有等着的人")
    }
    fn withdraw<'a>(
        &'a self,
        _: &'a LocalBot,
        _: &'a str,
        _: &'a str,
    ) -> BoxFuture<'a, Result<(), ContactFailure>> {
        unreachable!("测试里没有等着的人")
    }
}

pub(in crate::gateway) struct Recorded {
    pub(super) pushed: Mutex<Vec<String>>,
    receipts: Arc<crate::contacts::ApplyReceipts>,
    /// 按 Bot 名给的下一次应用结果，取一次就没了；没给的按成功。
    next: Mutex<std::collections::BTreeMap<String, ContactApply>>,
}

impl Recorded {
    pub(in crate::gateway) fn new(receipts: Arc<crate::contacts::ApplyReceipts>) -> Self {
        Self {
            pushed: Mutex::default(),
            receipts,
            next: Mutex::default(),
        }
    }

    pub(super) fn fail(&self, bot: &str, apply: ContactApply) {
        self.next.lock().unwrap().insert(bot.to_owned(), apply);
    }
}

impl Effects for Recorded {
    fn allowed_users_changed(&self, bot: &BotRef) -> tokio::sync::oneshot::Receiver<ContactApply> {
        let apply = self
            .next
            .lock()
            .unwrap()
            .remove(&bot.bot)
            .unwrap_or(ContactApply::Applied);
        let receipts = self.receipts.clone();
        let bot = bot.clone();
        let (done, wait) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            receipts.record(&bot, apply.clone());
            let _ = done.send(apply);
        });
        wait
    }

    fn notify_request(&self, keeper: &str, _: ContactRequestPush) {
        self.pushed.lock().unwrap().push(keeper.to_owned());
    }
}

pub(super) struct Home {
    app: axum::Router,
    tunnel: crate::tunnel::Tunnel,
    pub(super) effects: Arc<Recorded>,
    _dir: tempfile::TempDir,
}

const PLUGIN_ID: &str = "ai.nous.hermes";

pub(super) async fn home() -> Home {
    let dir = tempfile::tempdir().unwrap();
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
    let manager = Arc::new(PluginManager::new(
        Engine::unreachable_for_test(),
        Store::open(dir.path().join("plugins")).unwrap(),
        http.clone(),
        None,
        lifecycle,
        ImageWorker::in_process(),
    ));
    manager.bot_records_for_test(
        &PluginId::parse(PLUGIN_ID).unwrap(),
        &[
            (
                "alice",
                "@hermes-alice:test",
                BotKeeper::User {
                    username: "alice".into(),
                },
                "t1",
            ),
            (
                "bob",
                "@hermes-bob:test",
                BotKeeper::User {
                    username: "bob".into(),
                },
                "t2",
            ),
            ("helper", "@hermes-helper:test", BotKeeper::Household, "t3"),
        ],
    );
    let (tunnel, members) = loopback_tunnel_with(dir.path(), Default::default()).await;
    add_members(&members);
    let receipts = Arc::new(crate::contacts::ApplyReceipts::default());
    let effects = Arc::new(Recorded::new(receipts.clone()));
    let contacts = Contacts::open(
        dir.path().join("contacts.json"),
        "test",
        Ports {
            directory: Arc::new(PluginDirectory::new(
                manager.clone(),
                members.clone(),
                profile.clone(),
            )),
            link: Arc::new(Offline),
            invites: Arc::new(Offline),
            effects: effects.clone(),
            receipts,
            open_federation: false,
        },
    )
    .unwrap();
    let gateway = Gateway::new(
        public,
        profile,
        TOKEN.into(),
        members,
        manager,
        None,
        http,
        tunnel.clone(),
    )
    .with_contacts(Some(contacts));
    Home {
        app: router(Arc::new(gateway)),
        tunnel,
        effects,
        _dir: dir,
    }
}

impl Home {
    pub(super) fn device(&self, user: Option<&str>) -> iroh::EndpointId {
        let id = iroh::SecretKey::generate().public();
        self.tunnel
            .devices
            .add_if(id, None, user.map(str::to_owned), |_| true)
            .unwrap();
        id
    }

    pub(super) async fn call(
        &self,
        device: Option<iroh::EndpointId>,
        method: Method,
        path: &str,
        body: Value,
    ) -> (StatusCode, String, Value) {
        let reply = send_as(
            &self.app,
            device,
            method,
            CORE,
            path,
            &[("content-type", "application/json")],
            &body.to_string(),
        )
        .await;
        let kind = reply
            .headers
            .get("x-wonton-error")
            .map_or(String::new(), |v| v.to_str().unwrap().to_owned());
        let value = serde_json::from_str(reply.text()).unwrap_or(Value::Null);
        (reply.status, kind, value)
    }
}

pub(super) fn bot(name: &str) -> BotRef {
    BotRef {
        plugin_id: PLUGIN_ID.into(),
        bot: name.into(),
    }
}

pub(super) fn encoded(user: &str) -> String {
    user.replace('@', "%40").replace(':', "%3A")
}
