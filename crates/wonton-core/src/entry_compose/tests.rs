use super::*;
use crate::entry_settings::EntrySettings;
use serde_json::{Value, json};

fn settings() -> EntrySettings {
    EntrySettings {
        domain: "home.example".to_owned(),
        service_url: None,
        service_ca: None,
        relay_ca: None,
        registration: None,
        acme_directory: None,
        acme_ca: None,
        acme_resolvers: Vec::new(),
        acme_propagation_disable_ans: false,
        acme_email: None,
        acme_accept_terms: false,
        acme_network: "bridge".to_owned(),
        dns_provider: None,
        dns_env_file: None,
        external_certificate: false,
    }
}

fn tuwenel(rendered: &str) -> Value {
    serde_json::from_str::<Value>(rendered).unwrap()["services"]["tuwunel"].clone()
}

fn core_volumes(rendered: &str) -> Vec<String> {
    let volumes = &serde_json::from_str::<Value>(rendered).unwrap()["services"]["core"]["volumes"];
    // render 写的是字符串卷；断言只关心这两个挂载在不在，对象形式也按字符串比对。
    volumes
        .as_array()
        .unwrap()
        .iter()
        .map(|volume| match volume.as_str() {
            Some(text) => text.to_owned(),
            None => volume.to_string(),
        })
        .collect()
}

/// “不要名字”的安装也要能运行时签发：核心容器要挂 `entry/`（写 CSR、ACME 状态给 lego 按宿主
/// 路径绑挂）和 `entry-input/`（读 CA）。两种模式挂载一致，签发路径才只有一条。
#[test]
fn core_mounts_entry_paths_in_every_mode() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("entry/certs")).unwrap();
    std::fs::write(dir.path().join("entry/certs/site.pem"), "pem").unwrap();
    for rendered in [
        render(crate::install::COMPOSE, None, dir.path()).unwrap(),
        render(crate::install::COMPOSE, Some(&settings()), dir.path()).unwrap(),
    ] {
        let volumes = core_volumes(&rendered);
        assert!(
            volumes.contains(&"${WONTON_INSTALL_DIR}/entry:${WONTON_INSTALL_DIR}/entry".to_owned()),
            "core 没挂 entry：{volumes:?}"
        );
        assert!(
            volumes.contains(
                &"${WONTON_INSTALL_DIR}/entry-input:${WONTON_INSTALL_DIR}/entry-input:ro"
                    .to_owned()
            ),
            "core 没挂 entry-input：{volumes:?}"
        );
        assert_eq!(
            volumes
                .iter()
                .filter(|volume| volume.starts_with("${WONTON_INSTALL_DIR}/entry"))
                .count(),
            2,
            "entry 挂载重复了：{volumes:?}"
        );
    }
}

/// 内部名（`entry.wonton.internal`、插件别名）只有 Docker 的 127.0.0.11 认识；真实解析器
/// 对区外名字回 NXDOMAIN 时 glibc 不再回退，所以内置 DNS 必须排在最前。
#[test]
fn core_resolvers_ask_the_embedded_dns_before_the_configured_ones() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("entry/certs")).unwrap();
    std::fs::write(dir.path().join("entry/certs/site.pem"), "pem").unwrap();
    let mut settings = settings();
    settings.acme_resolvers =
        crate::entry_settings::parse_resolvers("192.0.2.53:53, 198.51.100.53:53").unwrap();
    let compose: Value = serde_json::from_str(
        &render(crate::install::COMPOSE, Some(&settings), dir.path()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        compose["services"]["core"]["dns"],
        json!(["127.0.0.11", "192.0.2.53", "198.51.100.53"])
    );
}

/// 联邦容器只该看见自己的文件：`secrets/` 根上的 `matrix-jwt.pem`（能签登录令牌）和
/// `hydra-secret`/`hydra.env`（`SECRETS_SYSTEM`）都不该挂进去。
#[test]
fn only_tuwunel_files_are_mounted_into_the_federation_container() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("entry/certs")).unwrap();
    std::fs::write(dir.path().join("entry/certs/site.pem"), "pem").unwrap();
    for rendered in [
        render(crate::install::COMPOSE, None, dir.path()).unwrap(),
        render(crate::install::COMPOSE, Some(&settings()), dir.path()).unwrap(),
    ] {
        let tuwenel = tuwenel(&rendered);
        let sources: Vec<String> = tuwenel["volumes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|volume| {
                let volume = volume.as_str().unwrap();
                volume.split(':').next().unwrap().to_owned()
            })
            .collect();
        assert_eq!(
            sources,
            [
                "tuwunel",
                "${WONTON_INSTALL_DIR}/secrets/tuwunel",
                "${WONTON_INSTALL_DIR}/secrets/peer-tls"
            ],
            "{sources:?}"
        );
        for source in &sources {
            assert!(!source.ends_with("/secrets"), "{source} 是 secrets 整目录");
            assert!(!source.contains("matrix-jwt"), "{source} 是核心私钥");
            assert!(!source.contains("hydra"), "{source} 是 Hydra 的主密钥");
        }
        assert_eq!(
            tuwenel["command"],
            json!([
                "-c",
                "/etc/tuwunel/tuwunel.toml",
                "-c",
                "/etc/tuwunel/wonton-fed.toml"
            ]),
            "第二份配置要落在挂进来的目录里"
        );
    }
}

/// 联邦名单在 `secrets/tuwunel/wonton-fed.toml`，配对变化时核心原地重写（ADR-0050）：整个 `secrets/`
/// 只读，这个子目录要单独挂成可写核心才写得了；旧的 `fed/` 挂载已废弃。
#[test]
fn core_can_rewrite_the_federation_list() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("entry/certs")).unwrap();
    std::fs::write(dir.path().join("entry/certs/site.pem"), "pem").unwrap();
    for rendered in [
        render(crate::install::COMPOSE, None, dir.path()).unwrap(),
        render(crate::install::COMPOSE, Some(&settings()), dir.path()).unwrap(),
    ] {
        // core 还挂着结构形式的 /dev 只读挂载，不是字符串；名单和密钥挂载都是字符串形式。
        let volumes: Vec<String> =
            serde_json::from_str::<Value>(&rendered).unwrap()["services"]["core"]["volumes"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|volume| volume.as_str().map(str::to_owned))
                .collect();
        assert!(
            volumes.contains(
                &"${WONTON_INSTALL_DIR}/secrets:${WONTON_INSTALL_DIR}/secrets:ro".to_owned()
            ),
            "secrets 根目录要只读：{volumes:?}"
        );
        assert!(
            volumes.contains(
                &"${WONTON_INSTALL_DIR}/secrets/tuwunel:${WONTON_INSTALL_DIR}/secrets/tuwunel"
                    .to_owned()
            ),
            "联邦名单子目录要单独可写：{volumes:?}"
        );
        assert!(
            !volumes
                .iter()
                .any(|volume| volume.split(':').next().unwrap().ends_with("/fed")),
            "fed/ 挂载已废弃：{volumes:?}"
        );
    }
}

/// 入口和连接器由核心按设置建，compose 里只剩网络；edge 的子网和 isolated 照旧。
#[test]
fn networks_render_without_the_entry_services() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("entry/certs")).unwrap();
    std::fs::write(dir.path().join("entry/certs/site.pem"), "pem").unwrap();
    let compose: Value = serde_json::from_str(
        &render(crate::install::COMPOSE, Some(&settings()), dir.path()).unwrap(),
    )
    .unwrap();
    for service in ["entry", "connector"] {
        assert!(compose["services"].get(service).is_none(), "{service}");
    }
    assert_eq!(
        compose["networks"]["edge"]["ipam"]["config"][0]["subnet"],
        "10.90.0.0/24"
    );
    for network in ["clients", "edge"] {
        assert_eq!(compose["networks"][network]["internal"], true, "{network}");
        assert_eq!(
            compose["networks"][network]["driver_opts"]["com.docker.network.bridge.gateway_mode_ipv4"],
            "isolated",
            "{network}"
        );
        assert_eq!(
            compose["networks"][network]["driver_opts"]["com.docker.network.bridge.gateway_mode_ipv6"],
            "isolated",
            "{network}"
        );
    }
}

/// 没有入口设置也要接入 clients：8484 的绑定和主网关的排除地址在启动时就要定下来（ADR-0021）。
#[test]
fn compose_always_attaches_core_to_clients_network() {
    let dir = tempfile::tempdir().unwrap();
    let compose: Value =
        serde_json::from_str(&render(crate::install::COMPOSE, None, dir.path()).unwrap()).unwrap();
    assert!(compose["networks"]["clients"].is_object());
    assert_eq!(
        compose["services"]["core"]["networks"]["clients"],
        json!({"aliases": ["entry-gateway.wonton.internal"]})
    );
    assert_eq!(
        compose["services"]["core"]["environment"]["WONTON_ENTRY_LISTEN"],
        "entry-gateway.wonton.internal:8484"
    );
}

/// 配对前端的客户端 API 直给 Tuwunel：入口按这个别名在 clients 上找它，后端才不会 503。
#[test]
fn tuwunel_joins_the_clients_network_for_the_paired_frontend() {
    let dir = tempfile::tempdir().unwrap();
    let compose: Value =
        serde_json::from_str(&render(crate::install::COMPOSE, None, dir.path()).unwrap()).unwrap();
    assert_eq!(
        compose["services"]["tuwunel"]["networks"]["clients"],
        json!({"aliases": ["tuwunel.wonton.internal"]})
    );
    assert!(compose["services"]["tuwunel"]["networks"]["edge"].is_null());
    // 给 Tuwunel 加上新网络不能顶掉核心自己的两张网络：入口和隧道还按各自的别名找核心。
    assert_eq!(
        compose["services"]["core"]["networks"]["clients"],
        json!({"aliases": ["entry-gateway.wonton.internal"]})
    );
    assert!(
        compose["services"]["core"]["networks"]["core"]["aliases"]
            .as_array()
            .unwrap()
            .contains(&json!("tunnel.wonton.internal"))
    );
}

/// 主网关从一开始就不在入口地址上接连接：已攻破的入口读不到首次配对码。
#[test]
fn main_listener_excludes_clients_address_from_start() {
    let dir = tempfile::tempdir().unwrap();
    let compose: Value =
        serde_json::from_str(&render(crate::install::COMPOSE, None, dir.path()).unwrap()).unwrap();
    assert_eq!(
        compose["services"]["core"]["environment"]["WONTON_EXCLUDE_LISTEN"],
        "entry-gateway.wonton.internal"
    );
}

/// 入口配置由 `entry_haproxy` 生成：联邦名字进公网列表，配对前端照旧，crt-list 和配置一起落盘。
#[test]
fn write_publishes_the_haproxy_config_and_both_crt_lists() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("entry/certs")).unwrap();
    std::fs::write(dir.path().join("entry/certs/site.pem"), "pem").unwrap();
    write(dir.path(), &settings()).unwrap();
    let config = std::fs::read_to_string(dir.path().join("entry/haproxy.cfg")).unwrap();
    assert!(config.contains(
        "bind entry-edge.wonton.internal:8443 ssl crt-list /certs/public.crt-list strict-sni"
    ));
    assert!(config.contains("frontend paired"));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("entry/certs/public.crt-list")).unwrap(),
        "/certs/site.pem home.example probe.home.example\n"
    );
    assert!(
        std::fs::read_to_string(dir.path().join("entry/certs/lan.crt-list"))
            .unwrap()
            .is_empty()
    );
    assert!(
        std::fs::read_to_string(dir.path().join("entry/connector.cfg"))
            .unwrap()
            .contains("send-proxy-v2")
    );
}

/// 裸 IP（不带端口）也要渲染进核心的 `dns`，不能被静默丢掉（#226）。
#[test]
fn bare_resolver_ips_render_into_core_dns() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("entry/certs")).unwrap();
    std::fs::write(dir.path().join("entry/certs/site.pem"), "pem").unwrap();
    let mut settings = settings();
    settings.acme_resolvers = vec![
        "192.0.2.53".to_owned(),
        "198.51.100.53:5353".to_owned(),
        "2001:db8::53".to_owned(),
        "[2001:db8::54]:53".to_owned(),
    ];
    let compose: Value = serde_json::from_str(
        &render(crate::install::COMPOSE, Some(&settings), dir.path()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        compose["services"]["core"]["dns"],
        json!([
            "127.0.0.11",
            "192.0.2.53",
            "198.51.100.53",
            "2001:db8::53",
            "2001:db8::54"
        ])
    );
}

/// 隧道只绑核心在 core 网络上的地址（ADR-0021）：绑的别名只挂在那张网络上，被攻破的入口容器
/// 在 clients 网络上发到隧道端口的包落不到套接字；core 网络上的别名能被 Docker 的内嵌 DNS
/// 解析到核心在那里的地址。
#[test]
fn the_tunnel_binds_an_alias_that_only_exists_on_the_core_network() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("entry/certs")).unwrap();
    std::fs::write(dir.path().join("entry/certs/site.pem"), "pem").unwrap();
    let compose: Value = serde_json::from_str(
        &render(crate::install::COMPOSE, Some(&settings()), dir.path()).unwrap(),
    )
    .unwrap();
    let core = &compose["services"]["core"];
    assert_eq!(
        core["environment"]["WONTON_TUNNEL_BIND"],
        json!("tunnel.wonton.internal")
    );
    let aliases = core["networks"]["core"]["aliases"]
        .as_array()
        .expect("core 网络的 aliases");
    assert!(
        aliases.contains(&json!("tunnel.wonton.internal")),
        "core 网络上没有隧道别名：{aliases:?}"
    );
    assert_eq!(
        core["networks"]["clients"],
        json!({"aliases": ["entry-gateway.wonton.internal"]}),
        "入口别名要在 clients 网络上，不能和隧道别名同网络"
    );
}
