//! 带真实网关、假 Docker 和假插件后端的 Home，以及注册插件、发请求的夹具。

use super::*;

pub(super) struct Home {
    pub(super) app: Router,
    /// 主网关（经隧道的插件网页）。
    main: Router,
    pub(super) gateway: Arc<Gateway>,
    pub(super) manager: Arc<PluginManager>,
    pub(super) docker: FakeDocker,
    pub(super) backend: SocketAddr,
    received: Arc<Mutex<Vec<Received>>>,
    pub(super) install: std::path::PathBuf,
    /// 假插件后端和假 Tuwunel 的任务，跟着 Home 活着。
    _backend: tokio::task::JoinHandle<()>,
    pub(super) _fake: crate::matrix::fake::Fake,
    pub(super) _harness: Harness,
}

impl Home {
    pub(super) async fn start() -> Self {
        let h = Harness::start(None).await;
        let install = crate::gateway::clients_switches::clients_api_tests::prepare_entry_files(&h);
        h.docker.add_stranger_container(
            "wonton-core",
            serde_json::json!({"Labels":{"com.docker.compose.project":"wonton"}}),
        );
        for network in ["clients", "edge", "relay"] {
            h.docker.add_unlabeled_network(&format!("wonton_{network}"));
        }
        let domain = Domain::new(
            install.clone(),
            h.data_dir.clone(),
            h.docker.engine().await,
            None,
        );
        // 入口热加载走管理端口：假入口主进程回 `Success=1`，不然每次开关都等 10 秒连接超时。
        let (reload_addr, _reloads, _gate) =
            crate::gateway::clients_switches::clients_api_tests::master("Success=1\n", false, None)
                .await;
        let entry = EntryContainers::new(
            h.docker.engine().await,
            install.clone(),
            h.data_dir.clone(),
            Instance::default(),
            Some("wonton-core".into()),
        )
        .with_reload_addr(reload_addr);
        let access = Arc::new(
            crate::entry_access::EntryAccess::open(install.join("core/entry-access.json")).unwrap(),
        );
        access
            .save(wonton_protocol::PublicAccess { enabled: true })
            .unwrap();
        let entry = Arc::new(crate::entry_access::EntryAdmin::new(
            access,
            Some(Arc::new(entry)),
            install.clone(),
        ));
        let gateway = gateway(&h)
            .with_clients(Some(domain))
            .with_entry(Some(entry))
            .with_public_ingress_configured(true);
        let (backend, received, backend_task) = start_backend().await;
        let (fake, config) = crate::matrix::fake::start().await;
        let matrix = Arc::new(
            Matrix::connect(
                &config,
                &h.data_dir.join("clients-entry-matrix"),
                HttpClient::new(),
            )
            .await
            .unwrap(),
        );
        let mut gateway = gateway;
        let notices = Arc::new(crate::matrix::NoticeRoom::new(
            matrix.clone(),
            "owner",
            h.data_dir.join("clients-entry-notice-room"),
            Arc::new(Languages::default),
        ));
        gateway.matrix = Some(matrix);
        let gateway = Arc::new(gateway.with_notices(Some(notices.clone())));
        let manager = gateway.plugins.clone();
        manager.attach_clients_gateway(&gateway);
        let docker = h.docker.clone();
        let app = entry_router(gateway.clone());
        let main = crate::gateway::router(gateway.clone());
        Self {
            app,
            main,
            gateway,
            manager,
            docker,
            backend,
            received,
            install,
            _backend: backend_task,
            _fake: fake,
            _harness: h,
        }
    }

    /// 登记一个入口插件：真的记录写入（标签、开关）+ 部署时才解析的转发地址 + 网关代登录凭据。
    /// 假 Docker 里也放上 `clients.http.service` 的容器：`setup_done` 的 exec 要求容器存在。
    pub(super) fn register(&self, compose: &str, label: &str, lan: bool, public: bool) {
        let langs = Languages::from_header(None);
        let manifest = PluginPackage::manifest_of(compose, &langs).unwrap();
        let http = manifest
            .clients
            .as_ref()
            .and_then(|clients| clients.http.clone())
            .expect("清单里有 clients.http");
        self.manager.register_for_test(
            manifest.clone(),
            PluginStatus::Running,
            Some(self.backend.to_string()),
        );
        let instance = crate::plugin::names::Instance::default();
        let container = instance.container(&manifest.id.slug(), &http.service);
        self.docker.add_image_container(&container, "example/app:1");
        self.docker
            .add_unlabeled_network(&instance.network(&manifest.id.slug()));
        self.docker.add_endpoint(
            &instance.network(&manifest.id.slug()),
            "wonton-core",
            serde_json::json!({"IPAddress": "10.90.0.3"}),
        );
        if manifest
            .webui
            .as_ref()
            .is_some_and(|webui| webui.proxy.is_some())
        {
            let auth = ProxyAuth::resolve(&manifest, &Default::default(), &langs)
                .unwrap()
                .expect("sso: proxy 解析出凭据");
            self.manager.proxy_for_test(&manifest.id, auth);
        }
        self.manager
            .clients_route_for_test(&manifest.id, http, Some(self.backend.to_string()));
        self.manager
            .clients_entry_for_test(&manifest.id, label, lan, public);
        // 重建会从记录里的 compose 重新渲染：换成真包，不然只剩空 services。
        let mut record = self.manager.record_for_test(&manifest.id).unwrap();
        record.source = compose.to_owned();
        record.granted_permissions = vec![crate::plugin::Permission::NetworkClients];
        self.manager.store().save(&record).unwrap();
    }

    pub(super) fn host(&self, label: &str) -> String {
        let server = self.server();
        format!("{label}.{server}")
    }

    pub(super) fn lan_host(&self, label: &str) -> String {
        let server = self.server();
        format!("{label}.lan.{server}")
    }

    pub(super) fn server(&self) -> String {
        self.gateway
            .matrix
            .as_ref()
            .expect("测试里的 Matrix 服务器名")
            .server_name()
            .to_owned()
    }

    async fn request(
        &self,
        method: Method,
        host: &str,
        path: &str,
        headers: &[(&str, &str)],
    ) -> Reply {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, host);
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let request = builder.body(Body::empty()).unwrap();
        Reply::of(self.app.clone().oneshot(request).await.unwrap()).await
    }

    pub(super) async fn get(&self, host: &str, path: &str, headers: &[(&str, &str)]) -> Reply {
        self.request(Method::GET, host, path, headers).await
    }

    pub(super) async fn main_request(
        &self,
        method: Method,
        host: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Reply {
        let port = self.gateway.public.port;
        let mut builder = Request::builder()
            .method(method)
            .uri(format!("http://{host}:{port}{path}"))
            .header(header::HOST, format!("{host}:{port}"));
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let request = builder.body(Body::from(body.to_owned())).unwrap();
        Reply::of(self.main.clone().oneshot(request).await.unwrap()).await
    }
    /// 主人令牌的一次入口开关。
    pub(super) async fn switch(&self, id: &str, kind: &str, enabled: bool) -> Reply {
        let bearer = format!("Bearer {}", crate::gateway::tests::TOKEN);
        let body = serde_json::json!({"enabled": enabled}).to_string();
        self.main_request(
            Method::PUT,
            self.gateway.public.base_domain.as_str(),
            &wonton_protocol::clients_entry_path(id, kind),
            &[
                ("authorization", &bearer),
                ("x-wonton-clients", "1"),
                ("content-type", "application/json"),
            ],
            &body,
        )
        .await
    }

    pub(super) fn upstream_hits(&self) -> Vec<Received> {
        self.received.lock().unwrap().clone()
    }
}
