//! 代理变量的注入：有代理时每个联网服务都写，compose 写的 `NO_PROXY` 并进核心名单，共用网络的服务照写；没代理时只有空 URL。

use super::*;

#[test]
fn with_a_proxy_every_networked_service_of_an_egress_plugin_gets_the_variables() {
    let compose = package(
        "  web:\n    image: nginx\n    environment:\n      SEARX_PROXY: ${WONTON_PROXY_URL}\n    \
         healthcheck:\n      test: wget -q http://127.0.0.1/\n  \
         db:\n    image: postgres\n    environment:\n      HTTP_PROXY: \"\"\n  \
         sealed:\n    image: busybox\n    network_mode: none\n    \
         healthcheck:\n      test: wget -q http://127.0.0.1/",
        "  permissions: [network.egress]",
    );
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let (_, plan) = with_proxy(&package);

    let web = super::env_of(service(&plan, "web"));
    assert!(web.contains(&format!("HTTP_PROXY={PROXY_URL}")), "{web:?}");
    assert!(web.contains(&format!("SEARX_PROXY={PROXY_URL}")), "{web:?}");
    let no_proxy = web.iter().find(|l| l.starts_with("NO_PROXY=")).unwrap();
    assert!(no_proxy.contains(",db,sealed,web,"), "{no_proxy}");
    assert!(no_proxy.contains(",.localhost"), "{no_proxy}");
    let db = super::env_of(service(&plan, "db"));
    assert!(
        db.contains(&"HTTP_PROXY=".to_owned()),
        "compose 写的优先：{db:?}"
    );
    let test = |name| {
        service(&plan, name)
            .body
            .healthcheck
            .clone()
            .unwrap()
            .test
            .unwrap()
    };
    assert!(
        test("web")[1].starts_with("unset http_proxy"),
        "{:?}",
        test("web")
    );

    // 没有网络的服务不写，健康检查也不改。
    let sealed = super::env_of(service(&plan, "sealed"));
    assert!(sealed.iter().all(|l| !l.contains("PROXY")), "{sealed:?}");
    assert_eq!(test("sealed")[1], "wget -q http://127.0.0.1/");
}

#[test]
fn compose_written_no_proxy_is_merged_into_every_networked_service() {
    let compose = package(
        "  web:\n    image: nginx\n    environment:\n      NO_PROXY: \"localhost,web\"\n  \
         hub:\n    image: nginx\n    environment:\n      no_proxy: internal.example\n  \
         db:\n    image: postgres",
        "  permissions: [network.egress]",
    );
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let (_, plan) = with_proxy(&package);

    // 服务名按字典序：db、hub、web；私有网段在名单末尾。
    let private = ".local,.lan,.home.arpa,10.0.0.0/8,100.64.0.0/10,169.254.0.0/16,\
                   172.16.0.0/12,192.168.0.0/16";
    let web = super::env_of(service(&plan, "web"));
    assert_eq!(
        web.iter().find(|l| l.starts_with("NO_PROXY=")).unwrap(),
        &format!(
            "NO_PROXY=localhost,web,.localhost,127.0.0.1,::1,.wonton.internal,db,hub,\
             {private}"
        )
    );
    let hub = super::env_of(service(&plan, "hub"));
    assert_eq!(
        hub.iter().find(|l| l.starts_with("no_proxy=")).unwrap(),
        &format!(
            "no_proxy=internal.example,localhost,.localhost,127.0.0.1,::1,\
             .wonton.internal,db,hub,web,{private}"
        )
    );
    // 没写的照常拿到完整名单。
    let db = super::env_of(service(&plan, "db"));
    assert_eq!(
        db.iter().find(|l| l.starts_with("NO_PROXY=")).unwrap(),
        &format!(
            "NO_PROXY=localhost,.localhost,127.0.0.1,::1,.wonton.internal,db,hub,web,\
             {private}"
        )
    );
}

#[test]
fn network_mode_shared_service_gets_the_same_egress_route_and_local_healthcheck() {
    let source = package(
        "  web:\n    image: nginx\n  sidecar:\n    image: busybox\n    network_mode: service:web\n    \
         healthcheck:\n      test: wget -q http://127.0.0.1/",
        "  permissions: [network.egress]",
    );
    let (_, plan) = with_proxy(&PluginPackage::parse(&source, &super::langs()).unwrap());
    let sidecar = service(&plan, "sidecar");
    assert!(super::env_of(sidecar).contains(&format!("HTTP_PROXY={PROXY_URL}")));
    assert!(sidecar.body.networking_config.is_none());
    assert_eq!(
        sidecar
            .body
            .healthcheck
            .as_ref()
            .unwrap()
            .test
            .as_ref()
            .unwrap(),
        &[
            "CMD-SHELL",
            "unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY; wget -q http://127.0.0.1/"
        ]
    );
}

#[test]
fn without_a_proxy_only_the_empty_url_variable_is_injected() {
    let compose = package(
        "  web:\n    image: nginx\n    environment:\n      SEARX_PROXY: ${WONTON_PROXY_URL}\n    \
         healthcheck:\n      test: wget -q http://127.0.0.1/",
        "  permissions: [network.egress]",
    );
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let plan = render(&package, &dry_run_context(&package), &super::langs()).unwrap();
    let web = service(&plan, "web");
    assert_eq!(super::env_of(web), ["SEARX_PROXY="]);
    let test = web.body.healthcheck.clone().unwrap().test.unwrap();
    assert_eq!(test[1], "wget -q http://127.0.0.1/");
}

#[test]
fn a_plugin_without_egress_cannot_reference_the_proxy_url() {
    let compose = package(
        "  web:\n    image: nginx\n    environment:\n      P: ${WONTON_PROXY_URL}",
        "  permissions: []",
    );
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let error = render(&package, &dry_run_context(&package), &super::langs()).unwrap_err();
    assert!(error.to_string().contains("WONTON_PROXY_URL"), "{error}");
}
