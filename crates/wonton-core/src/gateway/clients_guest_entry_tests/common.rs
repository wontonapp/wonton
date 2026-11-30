//! 共用的插件清单、主人接口调用与连接夹具。

pub(super) use super::super::*;
use crate::clients::guests::COOKIE_NAME;
use crate::plugin::PluginId;

/// 只声明能接待访客、没有 `clients.http`。
pub(super) const GUEST_ONLY: &str = r#"
services:
  app:
    image: example/app:1
x-wonton:
  spec: '0.14'
  id: io.wonton.test.guests
  version: 1.0.0
  kind: app
  title: { zh: 访客示例, en: Guest example }
  description:
    zh: 访客链接的行为测试用
    en: For guest link behaviour tests
  permissions: [network.clients]
  webui:
    service: app
    port: 8080
    guests: true
"#;

/// 有自己的入口密码，也能接待访客。
pub(super) const GUEST_AND_HTTP: &str = r#"
services:
  app:
    image: example/app:1
x-wonton:
  spec: '0.14'
  id: io.wonton.test.guesthttp
  version: 1.0.0
  kind: app
  title: { zh: 访客加登录示例, en: Guest and sign-in example }
  description:
    zh: 访客链接越过入口密码的行为测试用
    en: For guest links over the entry password
  permissions: [network.clients]
  clients:
    http:
      service: app
      port: 8080
      auth:
        gateway: {}
  webui:
    service: app
    port: 8080
    guests: true
    sso: proxy
    proxy:
      headers:
        X-Remote-User: "{user}"
"#;

impl Home {
    /// 登记一个能接待访客的插件，开关和标签照常写进记录。
    pub(super) fn register_guests(
        &self,
        compose: &str,
        label: &str,
        lan: bool,
        public: bool,
    ) -> PluginId {
        let langs = crate::plugin::languages::Languages::from_header(None);
        let manifest = crate::plugin::PluginPackage::manifest_of(compose, &langs).unwrap();
        assert!(
            manifest.webui.as_ref().is_some_and(|webui| webui.guests),
            "compose 要声明 webui.guests"
        );
        let id = manifest.id.clone();
        self.manager.register_for_test(
            manifest.clone(),
            crate::plugin::PluginStatus::Running,
            Some(self.backend.to_string()),
        );
        let instance = crate::plugin::names::Instance::default();
        self.docker
            .add_unlabeled_network(&instance.network(&manifest.id.slug()));
        self.docker.add_endpoint(
            &instance.network(&manifest.id.slug()),
            "wonton-core",
            serde_json::json!({"IPAddress": "10.90.0.3"}),
        );
        if let Some(http) = manifest
            .clients
            .as_ref()
            .and_then(|clients| clients.http.clone())
        {
            let container = instance.container(&manifest.id.slug(), &http.service);
            self.docker.add_image_container(&container, "example/app:1");
            self.manager
                .clients_route_for_test(&manifest.id, http, Some(self.backend.to_string()));
        }
        if manifest
            .webui
            .as_ref()
            .is_some_and(|webui| webui.proxy.is_some())
        {
            let auth = crate::plugin::proxy_auth::ProxyAuth::resolve(
                &manifest,
                &Default::default(),
                &langs,
            )
            .unwrap()
            .expect("sso: proxy 解析出凭据");
            self.manager.proxy_for_test(&manifest.id, auth);
        }
        self.manager
            .clients_entry_for_test(&manifest.id, label, lan, public);
        let mut record = self.manager.record_for_test(&manifest.id).unwrap();
        record.source = compose.to_owned();
        record.granted_permissions = vec![crate::plugin::Permission::NetworkClients];
        self.manager.store().save(&record).unwrap();
        id
    }

    /// 主人令牌的一次客户端接口调用。
    pub(super) async fn api(&self, method: Method, path: &str, body: &str) -> Reply {
        let bearer = format!("Bearer {}", crate::gateway::tests::TOKEN);
        self.main_request(
            method,
            self.gateway.public.base_domain.as_str(),
            path,
            &[
                ("authorization", &bearer),
                ("x-wonton-clients", "1"),
                ("content-type", "application/json"),
            ],
            body,
        )
        .await
    }

    /// 建一条链接，返回（id，令牌），令牌从返回的地址末段取。
    pub(super) async fn guest(&self, id: &PluginId, path: Option<&str>) -> (String, String) {
        let body = serde_json::json!({"label": "聚会", "ttl_seconds": 0, "path": path});
        let reply = self
            .api(
                Method::POST,
                &wonton_protocol::clients_guests_path(id.as_str()),
                &body.to_string(),
            )
            .await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
        let json = reply.json();
        let url = json["url"].as_str().unwrap();
        let token = url.rsplit('/').next().unwrap().to_owned();
        (json["id"].as_str().unwrap().to_owned(), token)
    }

    /// 打开链接，返回响应。
    pub(super) async fn open(&self, host: &str, entry: &str, token: &str) -> Reply {
        self.get(
            host,
            &format!("/_wonton/guest/{token}"),
            &[("x-wonton-entry", entry)],
        )
        .await
    }

    pub(super) fn crt_list(&self, kind: &str) -> String {
        std::fs::read_to_string(self.install.join(format!("entry/certs/{kind}.crt-list"))).unwrap()
    }

    pub(super) fn cookie_header(token: &str) -> String {
        format!("{COOKIE_NAME}={token}")
    }
}

/// 用访客 Cookie 打开一个协议升级的连接，并等回显确认已经升级。
pub(super) async fn connect_upgraded(
    home: &Home,
    host: &str,
    cookie: &str,
) -> tokio::net::TcpStream {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (listener, addr) = crate::gateway::fakes::bind().await;
    crate::gateway::fakes::serve(listener, home.app.clone()).await;
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let request = format!(
        "GET /ws HTTP/1.1\r\nHost: {host}\r\nConnection: Upgrade\r\nUpgrade: echo\r\n\
         x-wonton-entry: lan\r\nCookie: {cookie}; app_session=keep\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).await.unwrap();
        head.push(byte[0]);
    }
    stream.write_all(b"ping").await.unwrap();
    let mut frame = [0u8; 4];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut frame))
        .await
        .expect("等到回显")
        .unwrap();
    assert_eq!(&frame, b"ping");
    // `app_session` 还留着，说明访客 Cookie 被删掉、别的 Cookie 没事。
    let hit = home.upstream_hits().last().unwrap().clone();
    assert_eq!(hit.cookie(), "app_session=keep");
    stream
}
