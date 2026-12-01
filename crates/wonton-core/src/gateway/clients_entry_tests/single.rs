//! 单地址（`single_host`）夹具：插件清单、登记、DNS 服务商和三条路请求。

use super::*;

pub(super) const SINGLE_APP: &str = r#"
services:
  app:
    image: example/app:1
    environment:
      URL: ${WONTON_EXTERNAL_URL}
      WONTON_EXTERNAL_URL: ${WONTON_EXTERNAL_URL}
  side:
    image: example/app:1
x-wonton:
  spec: '0.14'
  id: io.wonton.test.single
  version: 1.0.0
  kind: app
  title: { zh: 单地址示例, en: Single host example }
  description:
    zh: 规范对外地址的行为测试用
    en: For external URL behaviour tests
  permissions: [network.clients]
  clients:
    http:
      service: app
      port: 8080
      single_host: true
      auth:
        app:
          setup_done: [sh, /wonton/setup-done.sh]
  webui:
    service: app
    port: 8080
    sso: proxy
    proxy:
      headers:
        X-Remote-User: "{user}"
"#;

pub(super) const SINGLE_ID: &str = "io.wonton.test.single";
pub(super) const CANONICAL: &str = "single.home.example.test";

pub(super) fn single() -> crate::plugin::PluginId {
    crate::plugin::PluginId::parse(SINGLE_ID).unwrap()
}

/// 登记单地址插件；给两个服务的镜像都放行，重建时不用拉镜像。
pub(super) fn register(home: &Home) {
    home.register(SINGLE_APP, "single", true, true);
    let instance = crate::plugin::names::Instance::default();
    for service in ["app", "side"] {
        home.docker.add_image_container(
            &instance.container("io.wonton.test.single", service),
            "example/app:1",
        );
    }
}

/// 只改设置里的 DNS 服务商，不签证书。
pub(super) fn set_provider(home: &Home, provider: &str) {
    let store = serde_json::json!({
        "suffix": "home.example.test",
        "provider": provider,
        "credentials": {"TOKEN": "x"},
        "terms_accepted": true,
    });
    std::fs::write(home.install.join("entry/domain.json"), store.to_string()).unwrap();
}

pub(super) async fn single_value(home: &Home) -> String {
    let record = home.manager.record_for_test(&single()).unwrap();
    crate::clients::external_url::for_record(&home.gateway, &record)
        .await
        .unwrap()
}

/// 三条路各请求一次，返回（上游收到的头，客户端发出去的 Host）。
pub(super) async fn three_ways(home: &Home) -> Vec<(Received, String)> {
    let before = home.upstream_hits().len();
    let public_host = home.host("single");
    let public = home.get(&public_host, "/", &entry_public()).await;
    assert_eq!(public.status, StatusCode::OK, "{}", public.text());
    let lan_host = format!("{}:8483", home.lan_host("single"));
    let lan = home.get(&lan_host, "/", &entry_lan()).await;
    assert_eq!(lan.status, StatusCode::OK, "{}", lan.text());
    let host = format!("{}.{}", single().slug(), home.gateway.public.base_domain);
    let cookie = session(home, &host).await;
    let tunnel_host = format!("{host}:{}", home.gateway.public.port);
    let tunnel = home
        .main_request(Method::GET, &host, "/", &[("cookie", cookie.as_str())], "")
        .await;
    assert_eq!(tunnel.status, StatusCode::OK, "{}", tunnel.text());
    home.upstream_hits()[before..]
        .iter()
        .cloned()
        .zip([public_host, lan_host, tunnel_host])
        .collect()
}

/// 登录核心、换交接码、在插件域名兑换会话。
pub(super) async fn session(home: &Home, host: &str) -> String {
    let form = format!("token={}", crate::gateway::tests::TOKEN);
    let login = home
        .main_request(
            Method::POST,
            home.gateway.public.base_domain.as_str(),
            "/_wonton/login",
            &[("content-type", "application/x-www-form-urlencoded")],
            &form,
        )
        .await;
    assert_eq!(login.status, StatusCode::SEE_OTHER, "{}", login.text());
    let core = login.headers[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let to = format!("http://{host}:{}/hello", home.gateway.public.port);
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("to", &to)
        .finish();
    let handoff = home
        .main_request(
            Method::GET,
            home.gateway.public.base_domain.as_str(),
            &format!("/_wonton/sso?{query}"),
            &[("cookie", &core)],
            "",
        )
        .await;
    assert_eq!(handoff.status, StatusCode::SEE_OTHER);
    let target = url::Url::parse(&handoff.location()).unwrap();
    let redeem = home
        .main_request(
            Method::GET,
            host,
            &format!("{}?{}", target.path(), target.query().unwrap()),
            &[],
            "",
        )
        .await;
    assert_eq!(redeem.status, StatusCode::SEE_OTHER);
    redeem
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .find_map(|value| {
            let value = value.to_str().unwrap();
            value
                .starts_with(crate::gateway::APP_COOKIE)
                .then(|| value.split(';').next().unwrap().to_owned())
        })
        .unwrap()
}
