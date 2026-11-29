//! 共用的网关、设备、回复夹具和请求辅助。

use super::*;

pub(crate) struct Home {
    pub(crate) app: Router,
    pub(crate) tunnel: Tunnel,
    pub(crate) device: TunnelPeer,
    pub(crate) f: Fixture,
    pub(crate) members: Arc<crate::members::Members>,
}

pub(crate) async fn home() -> Home {
    home_with(None).await
}

/// `tusd` 是 tusd 的 `host:port`。
pub(crate) async fn home_with(tusd: Option<String>) -> Home {
    home_at(Fixture::new(), tusd).await
}

/// 用调用方先建好的目录建 home：要先起 tusd（端口由它自己挑）、再把这个端口交给网关时用。
pub(crate) async fn home_at(f: Fixture, tusd: Option<String>) -> Home {
    let paired = paired_gateway(f.dir.path()).await;
    let gateway = paired
        .gateway
        .with_files(Some(f.files.clone()))
        .with_tusd(tusd);
    Home {
        app: router(Arc::new(gateway)),
        tunnel: paired.tunnel,
        device: paired.device,
        f,
        members: paired.members,
    }
}

/// 只配了一台设备（主人的）的网关，插件管理连不上 Docker；各接口的测试再接上自己的服务。
pub(crate) struct Paired {
    pub(crate) gateway: Gateway,
    pub(crate) tunnel: Tunnel,
    pub(crate) device: TunnelPeer,
    pub(crate) members: Arc<crate::members::Members>,
}

pub(crate) async fn paired_gateway(dir: &std::path::Path) -> Paired {
    let public = PublicUrls {
        scheme: "http".into(),
        base_domain: CORE.into(),
        port: 18480,
    };
    let http = HttpClient::new();
    let profile = OwnerStore::for_test(dir, &owner());
    let lifecycle = LifecycleConfig {
        public: public.clone(),
        data_dir: dir.to_owned(),
        apps_dir: dir.join("apps"),
        shares_dir: dir.join("shares"),
        relay_dir: dir.join("relay"),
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
    let manager = Arc::new(PluginManager::new(
        Engine::unreachable_for_test(),
        Store::open(dir.join("plugins")).unwrap(),
        http.clone(),
        None,
        lifecycle,
        ImageWorker::in_process(),
    ));
    let (tunnel, members) = loopback_tunnel(dir).await;
    let key = SecretKey::generate();
    tunnel.devices.add(key.public(), None).unwrap();
    let gateway = Gateway::new(
        public,
        profile,
        TOKEN.into(),
        members.clone(),
        manager,
        None,
        http,
        tunnel.clone(),
    );
    Paired {
        gateway,
        tunnel,
        device: TunnelPeer(key.public()),
        members,
    }
}

pub(crate) struct Reply {
    pub(crate) status: StatusCode,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Vec<u8>,
}

impl Reply {
    pub(crate) fn error_kind(&self) -> &str {
        self.headers
            .get("x-wonton-error")
            .map_or("", |v| v.to_str().unwrap())
    }

    pub(crate) fn header(&self, name: impl header::AsHeaderName) -> &str {
        self.headers.get(name).map_or("", |v| v.to_str().unwrap())
    }

    pub(crate) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

impl Home {
    pub(crate) async fn send(&self, request: Request<Body>) -> Reply {
        let response = self.app.clone().oneshot(request).await.unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        let body = response.into_body().collect().await.unwrap().to_bytes();
        Reply {
            status,
            headers,
            body: body.to_vec(),
        }
    }

    /// 已配对设备带着请求头发的请求。
    pub(crate) fn request(&self, method: Method, path: &str) -> hyper::http::request::Builder {
        Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, format!("{CORE}:18480"))
            .header("x-wonton-files", "1")
            .extension(self.device)
    }

    pub(crate) async fn call(&self, method: Method, path: &str) -> Reply {
        self.send(self.request(method, path).body(Body::empty()).unwrap())
            .await
    }

    pub(crate) async fn get(&self, path: &str) -> Reply {
        self.call(Method::GET, path).await
    }

    pub(crate) async fn range(&self, path: &str, range: &str, if_range: Option<&str>) -> Reply {
        let mut request = self.request(Method::GET, path).header(header::RANGE, range);
        if let Some(if_range) = if_range {
            request = request.header(header::IF_RANGE, if_range);
        }
        self.send(request.body(Body::empty()).unwrap()).await
    }

    pub(crate) async fn post(&self, path: &str, body: &Value) -> Reply {
        let request = self
            .request(Method::POST, path)
            .body(Body::from(body.to_string()))
            .unwrap();
        self.send(request).await
    }
}

pub(crate) fn content(id: &FileId) -> String {
    format!("/_wonton/files/{id}/content")
}

pub(crate) fn info(id: &FileId) -> String {
    format!("/_wonton/files/{id}")
}
