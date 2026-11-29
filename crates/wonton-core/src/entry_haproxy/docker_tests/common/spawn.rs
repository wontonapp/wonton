//! 起容器和整条链：容器名带着本次运行的随机实例名，DNS 里统一用固定别名。

use std::path::Path;

use crate::test_docker::Names;

use super::{Setup, must_docker, network_args, owned};

const CONNECTOR_ALIAS: &str = "connector.wonton.internal";

/// 起一个 HAProxy 容器：名字带着本次运行的随机实例名，DNS 里统一用固定别名。
#[allow(clippy::too_many_arguments)] // 网络、名字、地址、挂载、镜像和命令行各管各的。
pub(crate) fn start_container(
    names: &Names,
    network: &str,
    container: &str,
    address: &str,
    ip6: Option<&str>,
    aliases: &[&str],
    mounts: &[(String, String)],
    image: &str,
    entrypoint: &str,
    command: &[&str],
) {
    let mut args = vec![
        "run".to_owned(),
        "-d".to_owned(),
        "--name".to_owned(),
        container.to_owned(),
        "--entrypoint".to_owned(),
        entrypoint.to_owned(),
    ];
    args.extend(network_args(network, names, address, aliases));
    if let Some(ip6) = ip6 {
        args.push("--ip6".to_owned());
        args.push(ip6.to_owned());
    }
    for (host, guest) in mounts {
        args.push("-v".to_owned());
        args.push(format!("{host}:{guest}:ro"));
    }
    args.push(image.to_owned());
    for arg in command {
        args.push((*arg).to_owned());
    }
    must_docker(&owned(&args));
}

pub(crate) struct Spawned {
    pub(crate) gateway: String,
    pub(crate) entry: String,
    pub(crate) connector: String,
    pub(crate) connector_b: String,
    pub(crate) client_a: String,
    pub(crate) client_b: String,
}

#[allow(clippy::too_many_arguments)] // 测试夹具的整套地址、配置和镜像，拆开反而看不清。
pub(crate) fn spawn_chain(
    names: &mut Names,
    setup: &Setup,
    image: &str,
    image_curl: &str,
    certs: &Path,
    config: &str,
    gateway_cfg: &Path,
    connector_cfg: &Path,
) -> Spawned {
    let gateway = names.oneshot_container("gateway");
    let entry = names.oneshot_container("entry");
    let connector = names.oneshot_container("connector-a");
    let connector_b = names.oneshot_container("connector-b");
    let http = ["-W", "-db", "-f", "/c/haproxy.cfg"];
    start_container(
        names,
        &setup.network,
        &gateway,
        &setup.backend4,
        None,
        &["entry-gateway.wonton.internal"],
        &[(
            gateway_cfg.display().to_string(),
            "/c/haproxy.cfg".to_owned(),
        )],
        image,
        "haproxy",
        &http,
    );
    start_container(
        names,
        &setup.network,
        &entry,
        &setup.entry4,
        None,
        &[
            "entry-edge.wonton.internal",
            "entry.wonton.internal",
            "entry-lanfwd.wonton.internal",
            "lanfwd.wonton.internal",
        ],
        &[
            (certs.display().to_string(), "/certs".to_owned()),
            (config.to_owned(), "/c/haproxy.cfg".to_owned()),
        ],
        image,
        "haproxy",
        &http,
    );
    // 两个连接器共用一个别名：入口按名字认对端，两个地址都要能过；IPv6 落在同一个 /64。
    for (name, address, ip6) in [
        (&connector, &setup.connector4, &setup.connector6),
        (&connector_b, &setup.connector4b, &setup.connector6b),
    ] {
        start_container(
            names,
            &setup.network,
            name,
            address,
            Some(ip6),
            &[CONNECTOR_ALIAS],
            &[(
                connector_cfg.display().to_string(),
                "/c/haproxy.cfg".to_owned(),
            )],
            image,
            "haproxy",
            &http,
        );
    }
    let client_a = names.oneshot_container("client-a");
    let client_b = names.oneshot_container("client-b");
    for (name, address, ip6) in [
        (&client_a, &setup.client4a, &setup.client6a),
        (&client_b, &setup.client4b, &setup.client6b),
    ] {
        start_container(
            names,
            &setup.network,
            name,
            address,
            Some(ip6),
            &[],
            &[(certs.display().to_string(), "/certs".to_owned())],
            image_curl,
            "sleep",
            &["infinity"],
        );
    }
    Spawned {
        gateway,
        entry,
        connector,
        connector_b,
        client_a,
        client_b,
    }
}
