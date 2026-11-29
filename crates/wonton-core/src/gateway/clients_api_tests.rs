//! 客户端入口开关的接口、状态与重载行为；真实网关，假入口主进程。
//!
//! 各行为分在同名子模块，共用的网关、入口文件夹具留在这里。

use crate::clients::domain::Domain;
use crate::entry_containers::EntryContainers;
use crate::entry_settings::EntrySettings;
use crate::gateway::family_tests::send_as;
use crate::gateway::tests::{CORE, Harness, TOKEN};
use crate::members::MemberRecord;
use crate::plugin::PluginId;
use crate::plugin::languages::Languages;
use crate::plugin::names::Instance;
use crate::plugin::{PluginPackage, PluginStatus};
use axum::Router;
use hyper::{Method, StatusCode};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::Notify;

#[path = "clients_lan_tests.rs"]
mod clients_lan_tests;
#[path = "clients_switches_regression_tests.rs"]
mod clients_switches_regression_tests;

#[path = "clients_api_tests/access.rs"]
mod access;
#[path = "clients_api_tests/failure.rs"]
mod failure;
#[path = "clients_api_tests/forwarding.rs"]
mod forwarding;
#[path = "clients_api_tests/list.rs"]
mod list;
#[path = "clients_api_tests/open.rs"]
mod open;
#[path = "clients_api_tests/reload.rs"]
mod reload;
#[path = "clients_api_tests/uninstall.rs"]
mod uninstall;

struct Rig {
    h: Harness,
    gateway: Arc<super::Gateway>,
    app: Router,
    id: PluginId,
    install: std::path::PathBuf,
    reloads: Arc<AtomicUsize>,
    /// `*.lan` 记录的假解析器；`lan` 为假时没有，局域网入口一直是“还没检测过”。
    dns: Option<clients_lan_tests::FakeDns>,
    /// 要求“重载还卡着”的用例拿它控制假主进程：先 0 到达，再 1 放行。
    gate: Option<(Arc<Notify>, Arc<Notify>)>,
}

/// 假入口主进程：每来一条连接记一次，回 `reply`；`gated` 时先报到达、等放行再回。
/// 返回监听地址（入口的 reload_addr 就是它）、命中计数和放行/到达开关。
pub(crate) async fn master(
    reply: &'static str,
    gated: bool,
    // 从第几次到第几次之间回失败（0 起算，两端都含），给回的那种文本。
    fails: Option<(&'static str, usize, usize)>,
) -> (String, Arc<AtomicUsize>, Option<(Arc<Notify>, Arc<Notify>)>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let hits = Arc::new(AtomicUsize::new(0));
    let hit = hits.clone();
    let gate = Arc::new(Notify::new());
    let reached = Arc::new(Notify::new());
    let (g, r) = (gate.clone(), reached.clone());
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            hit.fetch_add(1, Ordering::SeqCst);
            if gated {
                r.notify_one();
                g.notified().await;
            }
            let mut byte = [0u8; 1];
            while socket.read_exact(&mut byte).await.is_ok() && byte[0] != b'\n' {}
            let hits_now = hit.load(Ordering::SeqCst);
            let failing = fails.is_some_and(|(_, from, to)| hits_now > from && hits_now <= to);
            let text = match fails {
                Some((text, _, _)) if failing => text,
                _ => reply,
            };
            let _ = socket.write_all(text.as_bytes()).await;
        }
    });
    let gate = gated.then_some((gate, reached));
    (addr, hits, gate)
}

impl Rig {
    async fn start(lan: bool, ingress: bool, public: bool) -> Self {
        Self::start_with_reload(lan, ingress, public, "Success=1\n", false, None).await
    }

    async fn start_with_reload(
        lan: bool,
        ingress: bool,
        public: bool,
        reply: &'static str,
        gated: bool,
        fails: Option<(&'static str, usize, usize)>,
    ) -> Self {
        let h = Harness::start(None).await;
        let id = register(&h);
        let dns = if lan {
            Some(clients_lan_tests::FakeDns::start(&["192.168.1.10"]).await)
        } else {
            None
        };
        let resolvers = dns.iter().map(|dns| dns.server.clone()).collect();
        let install = prepare_entry_files_with_resolvers(&h, resolvers);
        let (reload_addr, reloads, gate) = master(reply, gated, fails).await;
        let entry = EntryContainers::new(
            h.docker.engine().await,
            install.clone(),
            h.data_dir.clone(),
            Instance::default(),
            Some("wonton-core".into()),
        )
        .with_reload_addr(reload_addr);
        let domain = Domain::new(
            install.clone(),
            h.data_dir.clone(),
            h.docker.engine().await,
            None,
        );
        let access = Arc::new(
            crate::entry_access::EntryAccess::open(install.join("core/entry-access.json")).unwrap(),
        );
        access
            .save(wonton_protocol::PublicAccess { enabled: public })
            .unwrap();
        let entry = Arc::new(crate::entry_access::EntryAdmin::new(
            access,
            Some(Arc::new(entry)),
            install.clone(),
        ));
        let gateway = Arc::new(
            super::Gateway::new(
                h.gateway.public.clone(),
                h.gateway.owner.clone(),
                TOKEN.into(),
                h.members.clone(),
                h.manager.clone(),
                None,
                h.http.clone(),
                h.tunnel.clone(),
            )
            .with_entry(Some(entry))
            .with_clients(Some(domain))
            .with_public_ingress_configured(ingress)
            .with_public_access(public),
        );
        h.manager.attach_clients_gateway(&gateway);
        if lan {
            h.manager.lan_pass_for_test().await;
        }
        let app = crate::gateway::router(gateway.clone());
        Self {
            h,
            gateway,
            app,
            id,
            install,
            reloads,
            dns,
            gate,
        }
    }

    async fn switch(&self, kind: &str, enabled: bool) -> crate::gateway::tests::Reply {
        self.switch_id(&self.id, kind, enabled).await
    }

    async fn switch_id(
        &self,
        id: &PluginId,
        kind: &str,
        enabled: bool,
    ) -> crate::gateway::tests::Reply {
        let bearer = format!("Bearer {TOKEN}");
        send_as(
            &self.app,
            None,
            Method::PUT,
            CORE,
            &wonton_protocol::clients_entry_path(id.as_str(), kind),
            &[
                ("authorization", &bearer),
                ("x-wonton-clients", "1"),
                ("content-type", "application/json"),
            ],
            &json!({"enabled": enabled}).to_string(),
        )
        .await
    }

    fn crt_list(&self, kind: &str) -> String {
        std::fs::read_to_string(self.install.join(format!("entry/certs/{kind}.crt-list"))).unwrap()
    }

    fn reloads(&self) -> usize {
        self.reloads.load(Ordering::SeqCst)
    }
}

fn register(h: &Harness) -> PluginId {
    let manifest = PluginPackage::manifest_of(CLIENT_APP, &Languages::default()).unwrap();
    let http = manifest.clients.as_ref().unwrap().http.clone().unwrap();
    let id = manifest.id.clone();
    h.manager
        .register_for_test(manifest, PluginStatus::Running, None);
    h.manager
        .clients_route_for_test(&id, http, Some(h.upstream.to_string()));
    h.manager
        .clients_entry_for_test(&id, "client", false, false);
    let mut record = h.manager.record_for_test(&id).unwrap();
    record.source = CLIENT_APP.to_owned();
    record.granted_permissions = vec![crate::plugin::Permission::NetworkClients];
    h.manager.store().save(&record).unwrap();
    h.docker.add_image_container(
        &Instance::default().container(&id.slug(), "app"),
        "example/app:1",
    );
    h.docker.add_stranger_container(
        "wonton-core",
        json!({"Labels":{"com.docker.compose.project":"wonton"}}),
    );
    for network in ["clients", "edge", "relay"] {
        h.docker.add_unlabeled_network(&format!("wonton_{network}"));
    }
    id
}

pub(crate) fn prepare_entry_files(h: &Harness) -> std::path::PathBuf {
    prepare_entry_files_with_resolvers(h, Vec::new())
}

fn prepare_entry_files_with_resolvers(
    h: &Harness,
    acme_resolvers: Vec<String>,
) -> std::path::PathBuf {
    let install = h.data_dir.join("entry-test");
    std::fs::create_dir_all(install.join("entry/certs")).unwrap();
    let tls = rcgen::generate_simple_self_signed(vec![
        "home.example.test".into(),
        "*.home.example.test".into(),
        "*.lan.home.example.test".into(),
    ])
    .unwrap();
    std::fs::write(
        install.join("entry/certs/site.pem"),
        format!("{}{}", tls.cert.pem(), tls.signing_key.serialize_pem()),
    )
    .unwrap();
    let settings = EntrySettings {
        domain: "home.example.test".into(),
        service_url: None,
        service_ca: None,
        relay_ca: None,
        registration: None,
        acme_directory: None,
        acme_ca: None,
        acme_resolvers,
        acme_email: None,
        acme_accept_terms: false,
        acme_network: "bridge".into(),
        dns_provider: None,
        dns_env_file: None,
        acme_propagation_disable_ans: false,
        external_certificate: true,
    };
    std::fs::write(
        install.join("entry/settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    crate::entry_compose::write(&install, &settings).unwrap();
    install
}

const CLIENT_APP: &str = r#"
services:
  app:
    image: example/app:1
x-wonton:
  spec: '0.14'
  id: io.wonton.test.client
  version: 1.0.0
  kind: app
  title: { en: Client }
  description: { en: Client test }
  permissions: [network.clients]
  clients:
    http:
      service: app
      port: 8080
      auth:
        app:
          setup_done: ['true']
"#;
