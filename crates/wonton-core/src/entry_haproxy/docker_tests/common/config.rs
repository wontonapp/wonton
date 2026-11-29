//! 渲染出的配置和证书：写进临时目录给容器挂，`check_model` 让真 HAProxy `-c` 跑一遍。

use std::path::Path;

use crate::entry_compose::HAPROXY_IMAGE;
use crate::entry_haproxy::{Model, Trust, render};
use crate::test_docker::{Names, ensure_image};

use super::{SUFFIX, Setup, connected_engine, docker, must_docker, owned, subnets};

pub(crate) const BACKEND_CONFIG: &str = "global\ndefaults\n  mode http\n  timeout connect 5s\n  timeout client 60s\n  timeout server 60s\nfrontend b\n  bind [::]:8484\n  http-request set-var(txn.fail) str(1) if { req.hdr(x-fail) -m found }\n  http-after-response set-header X-Wonton-Auth-Failure 1 if { var(txn.fail) -m found }\n  http-request return status 200 content-type text/plain lf-string \"entry=%[req.hdr(X-Wonton-Entry)] real=%[req.hdr(X-Real-IP)] fwd=%[req.hdr(X-Forwarded-For)] host=%[req.hdr(Host)] und=%[req.hdr(X_Remote_User)]\"\n";

/// 连接器：PROXY v2 模式下带 `send-proxy-v2`；头信任模式（Cloudflare）是普通 TCP 转发，不带 PROXY 头。
pub(crate) fn connector_config(proxy: bool) -> String {
    let proxy = if proxy { " send-proxy-v2" } else { "" };
    format!(
        "global\ndefaults\n  mode tcp\n  timeout connect 5s\n  timeout client 60s\n  timeout server 60s\nfrontend p\n  bind [::]:8443\n  default_backend entry\nbackend entry\n  server entry entry-edge.wonton.internal:8443{proxy}\n"
    )
}

pub(crate) fn write_files(dir: &Path, trust: Trust, setup: &Setup, with_lan: bool) -> String {
    let mut model = Model::federation_only(SUFFIX, "cloud.example.test");
    model.public_labels = vec!["immich".to_owned()];
    model.lan_labels = vec!["forgejo".to_owned()];
    model.trust = trust;
    model.connectors = vec![setup.connector4.clone(), setup.connector4b.clone()];
    model.lan_forward = with_lan.then(|| setup.lan4.clone());
    let rendered = render(&model).unwrap();
    let certs = dir.join("certs");
    std::fs::create_dir_all(&certs).unwrap();
    // 证书和私钥同一个 PEM，和入口真正的发布方式一样。
    let tls = rcgen::generate_simple_self_signed(vec![
        format!("*.{SUFFIX}"),
        format!("*.lan.{SUFFIX}"),
        "cloud.example.test".to_owned(),
    ])
    .unwrap();
    std::fs::write(
        certs.join("site.pem"),
        format!("{}{}", tls.cert.pem(), tls.signing_key.serialize_pem()),
    )
    .unwrap();
    std::fs::write(certs.join("public.crt-list"), &rendered.public_crt_list).unwrap();
    std::fs::write(certs.join("lan.crt-list"), &rendered.lan_crt_list).unwrap();
    std::fs::write(dir.join("haproxy.cfg"), &rendered.config).unwrap();
    dir.join("haproxy.cfg").display().to_string()
}

pub(crate) fn check_model(trust: Trust) {
    let dir = tempfile::tempdir().unwrap();
    let engine = connected_engine();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let image = runtime.block_on(ensure_image(
        &engine,
        &wonton_test_images::image(HAPROXY_IMAGE),
    ));
    let mut names = Names::new();
    let network = names.oneshot_network("check");
    let (subnet4, subnet6) = subnets(names.name());
    must_docker(&[
        "network", "create", "--ipv6", "--subnet", &subnet4, "--subnet", &subnet6, &network,
    ]);
    let base4 = subnet4.trim_end_matches(".0/24");
    let base6 = subnet6.trim_end_matches("::/64");
    let setup = Setup {
        network: network.clone(),
        backend4: format!("{base4}.10"),
        entry4: format!("{base4}.11"),
        connector4: format!("{base4}.21"),
        connector4b: format!("{base4}.22"),
        connector6: format!("{base6}::21"),
        connector6b: format!("{base6}::22"),
        lan4: format!("{base4}.23"),
        client4a: format!("{base4}.31"),
        client4b: format!("{base4}.32"),
        client6a: format!("{base6}::31"),
        client6b: format!("{base6}::32"),
    };
    write_files(dir.path(), trust, &setup, true);
    let aliases = [
        "entry-edge.wonton.internal",
        "entry-lanfwd.wonton.internal",
        "entry.wonton.internal",
        "connector.wonton.internal",
        "lanfwd.wonton.internal",
        "entry-gateway.wonton.internal",
    ];
    let mut args = vec![
        "run".to_owned(),
        "--rm".to_owned(),
        "--network".to_owned(),
        network.clone(),
        "--ip".to_owned(),
        setup.entry4.clone(),
    ];
    for alias in aliases {
        args.push("--network-alias".to_owned());
        args.push(alias.to_owned());
    }
    args.extend([
        "-v".to_owned(),
        format!("{}:/certs:ro", dir.path().join("certs").display()),
        "-v".to_owned(),
        format!(
            "{}:/c/haproxy.cfg:ro",
            dir.path().join("haproxy.cfg").display()
        ),
        image,
        "-c".to_owned(),
        "-f".to_owned(),
        "/c/haproxy.cfg".to_owned(),
    ]);
    let command = owned(&args);
    // 退出码是 `haproxy -c` 的判词；有的版本静默退出，别指望它一定打 NOTICE。
    let (ok, text) = docker(&command);
    assert!(ok, "docker {command:?} 失败：{text}");
    assert!(!text.contains("[ALERT]"), "{text}");
}
