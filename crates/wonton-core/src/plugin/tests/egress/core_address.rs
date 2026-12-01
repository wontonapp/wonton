//! 核心的地址：只有代登录的插件拿得到，别的引用就报错；核心在容器里时接在留给它的地址上，地址不对就断开重接。

use super::*;

#[tokio::test]
async fn proxy_plugins_get_the_core_address_and_others_do_not() {
    let web = serve(Router::new().route("/", get(|| async { "ok" }))).await;
    let compose = package(
        "  web:\n    image: nginx\n    environment:\n      TRUSTED: ${WONTON_CORE_ADDRESS}/32",
        &format!(
            "  permissions: []\n  webui: {{service: web, port: {}, sso: proxy, \
             proxy: {{headers: {{Remote-User: \"{{user}}\"}}}}}}",
            web.port()
        ),
    );
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    // 核心直接跑在宿主上（开发时）：是网关地址。
    let m = manager_with(engine.clone(), &dir);
    m.install(&compose, &[], super::langs()).await.unwrap();
    let gateway = m.engine.network_gateway("wonton-app-test").await.unwrap();
    let env = docker.env(&container_name("app-test", "web"));
    assert!(env.contains(&format!("TRUSTED={gateway}/32")), "{env:?}");

    // 核心在容器里：是留给它的地址。网络按新建法建好后才算得出。
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let m = manager_in_container(engine, &dir);
    let network = "wonton-app-test";
    let var = m
        .core_address_var(&package.manifest, network)
        .await
        .unwrap();
    assert_eq!(
        var,
        Some(m.engine.core_address(network).await.unwrap().to_string())
    );

    // 不是代登录的插件不注入，引用了就报错。
    let other = PluginPackage::parse(&app(""), &super::langs()).unwrap();
    assert_eq!(
        m.core_address_var(&other.manifest, network).await.unwrap(),
        None
    );
    let compose = package_with_env_ref();
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let error = render(&package, &dry_run_context(&package), &super::langs()).unwrap_err();
    assert!(error.to_string().contains("WONTON_CORE_ADDRESS"), "{error}");
}

#[tokio::test]
async fn the_core_attaches_at_its_reserved_address_and_reconnects_when_it_is_wrong() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_in_container(engine.clone(), &dir);
    m.install(
        &app("network.egress"),
        &["network.egress".parse().unwrap()],
        super::langs(),
    )
    .await
    .unwrap();
    let network = "wonton-app-test";
    let endpoint = docker.endpoint(network, "wonton-core").unwrap();
    let address = m.engine.core_address(network).await.unwrap().to_string();
    assert_eq!(endpoint["IPAMConfig"]["IPv4Address"], address);
    assert_eq!(endpoint["GwPriority"], -1);

    // 核心容器还接着，但地址不对（比如手工接过）：断开重接。
    docker.add_endpoint(
        network,
        "wonton-core",
        json!({"IPAMConfig": {"IPv4Address": "172.30.0.77"}}),
    );
    docker.add_container("wonton-core", "app.other");
    let m = manager_in_container(engine, &dir);
    m.restore().await.unwrap();
    let endpoint = docker.endpoint(network, "wonton-core").unwrap();
    assert_eq!(endpoint["IPAMConfig"]["IPv4Address"], address);
}
