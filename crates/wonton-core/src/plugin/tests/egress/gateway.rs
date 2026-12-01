//! 核心在容器里时，宿主上的身份提供方经插件网络的网关访问核心。

use super::*;

#[tokio::test]
async fn on_the_host_oidc_plugins_reach_the_provider_through_their_own_network_gateway() {
    // 假 Docker 把插件容器的地址报成 127.0.0.1，安装最后一步检查的网页就是这个本机服务。
    let web = serve(Router::new().route("/", get(|| async { "ok" }))).await;
    let compose = package(
        "  web:\n    image: grafana\n    environment:\n      ISSUER: ${WONTON_OIDC_ISSUER}",
        &format!(
            "  permissions: []\n  webui: {{service: web, port: {}, sso: oidc, \
             oidc: {{redirect_paths: [/login]}}}}",
            web.port()
        ),
    );
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with_oidc(engine, &dir, super::fake_hydra().await);
    m.install(&compose, &[], super::langs()).await.unwrap();
    // 内部网络没有默认路由，host-gateway 走不通；经插件网络的网关（宿主上网桥的地址）访问核心。
    let gateway = m.engine.network_gateway("wonton-app-test").await.unwrap();
    let created = docker.created(&container_name("app-test", "web")).unwrap();
    assert_eq!(
        created["HostConfig"]["ExtraHosts"],
        json!([
            format!("auth.wonton.internal:{gateway}"),
            format!("app-test.wonton.localhost:{gateway}"),
        ])
    );
    assert_eq!(created["HostConfig"]["NetworkMode"], "wonton-app-test");
}
