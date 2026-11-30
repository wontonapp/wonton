//! 宿主网络的预览：配了代理要说清走代理，中继套接字路径过长要拦下。

use super::super::super::egress::address::ProxyAddress;
use super::super::super::egress::settings::Egress;
use super::super::super::fake_docker::FakeDocker;
use super::super::super::package::PluginPackage;
use super::super::manager::{manager_with, manager_with_relay_dir};
use super::super::package;
use super::common::*;
use super::host_relay::{HostRelay, Purpose};

/// 配了代理时宿主网络的服务也经代理：确认页要如实说，不能还说走宿主自己的路由。
#[tokio::test]
async fn the_preview_says_whether_host_network_services_use_the_proxy() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let compose = package(
        "  web:\n    image: nginx\n    network_mode: host\n    healthcheck: {test: ['CMD', 'true']}\n",
        "  webui: {service: web, port: 8123, sso: none}\n  permissions: [network.host, network.egress]",
    );
    let host = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let notice = |key: &str| crate::l10n::text(&english(), key, &[]);

    let direct = manager_with(engine.clone(), &dir);
    let preview = direct.preview_install(&host, &english()).await.unwrap();
    assert!(
        preview
            .notices
            .iter()
            .any(|n| n.text == notice("install-host-network-egress")),
        "{:?}",
        preview.notices
    );

    let proxy = Egress::new(
        Some(ProxyAddress::parse("http://proxy.lan:1", &english()).unwrap()),
        None,
    );
    let proxied = manager_with(engine, &dir).with_egress(proxy);
    let preview = proxied.preview_install(&host, &english()).await.unwrap();
    let texts: Vec<&str> = preview.notices.iter().map(|n| n.text.as_str()).collect();
    assert!(
        texts.contains(&notice("install-host-network-proxied").as_str()),
        "{texts:?}"
    );
    assert!(!texts.contains(&notice("install-host-network-egress").as_str()));
}

#[tokio::test]
async fn a_too_long_relay_socket_path_is_blocked_in_the_preview() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    // 套接字只在 `/run` 下按哈希命名（16 位加 `.sock`，末段 21 字节）；中继目录被指到长路径时仍然超上限，
    // 预检要报出来。join 的段之间还有一个分隔符字节。
    let base = dir.path().as_os_str().len();
    let relay_dir = dir.path().join("d".repeat(120 - base - 1));
    assert_eq!(
        relay_dir.join("0000000000000000.sock").as_os_str().len(),
        142
    );
    let m = manager_with_relay_dir(engine, &dir, &relay_dir);
    let host = package(
        "  web:\n    image: nginx\n    network_mode: host\n    healthcheck: {test: ['CMD', 'true']}\n",
        "  webui: {service: web, port: 8123, sso: none}\n  permissions: [network.host]",
    );
    let host = PluginPackage::parse(&host, &super::langs()).unwrap();
    let preview = m.preview_install(&host, &english()).await.unwrap();
    let blocked = preview.blocked.unwrap();
    let socket = super::host_relay::socket_path(
        &relay_dir,
        &Default::default(),
        "app-test",
        &HostRelay {
            purpose: Purpose::Webui,
            service: "web".to_owned(),
            port: 8123,
        },
    );
    let expected = crate::l10n::text(
        &english(),
        "plugin-install-relay-path-too-long",
        &[
            ("path", socket.display().to_string().into()),
            ("bytes", socket.as_os_str().len().into()),
            ("max", 107usize.into()),
        ],
    );
    assert_eq!(blocked, expected);
    // 中继镜像是核心自己的，已按摘要固定，不再提示未固定。
    let notices: Vec<&str> = preview.notices.iter().map(|n| n.text.as_str()).collect();
    assert!(
        !notices.iter().any(|n| n.contains("relay-webui")),
        "{notices:?}"
    );
}
