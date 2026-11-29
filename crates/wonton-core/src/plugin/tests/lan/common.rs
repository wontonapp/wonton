//! 假宿主网络和安装、断言用的共享夹具。

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::super::super::fake_docker::FakeDocker;
use super::super::super::lan::probe::{DefaultRoute, HostAddress, HostInterface, HostNetwork};
use super::super::super::lan::{Detector, Lan};
use super::super::super::names::container_name;
use super::super::super::{Permission, PluginManager, PluginPackage, PluginStatus};
use super::super::manager::manager_with;
use super::super::package;

pub(in super::super) type Host = Arc<Mutex<Result<HostNetwork, String>>>;

fn nic(name: &str, addresses: &[&str]) -> HostInterface {
    HostInterface {
        name: name.into(),
        physical: true,
        addresses: addresses
            .iter()
            .map(|a| HostAddress {
                ip: a.parse().unwrap(),
                secondary: false,
                prefix: 24,
            })
            .collect(),
        ..Default::default()
    }
}

/// 有线 eno1 走默认路由，另有 Wi-Fi、Tailscale 和 Docker 的默认网桥。
pub(in super::super) fn host(eno1: &[&str]) -> HostNetwork {
    let mut wifi = nic("wlp2s0", &["192.168.0.11"]);
    wifi.devtype = Some("wlan".into());
    let mut tailscale = nic("tailscale0", &["100.101.102.103"]);
    tailscale.physical = false;
    tailscale.tun = true;
    let mut docker0 = nic("docker0", &["172.17.0.1"]);
    docker0.devtype = Some("bridge".into());
    docker0.physical = false;
    HostNetwork {
        routes: vec![
            DefaultRoute {
                interface: "eno1".into(),
                metric: 100,
            },
            DefaultRoute {
                interface: "wlp2s0".into(),
                metric: 600,
            },
        ],
        interfaces: vec![nic("eno1", eno1), wifi, tailscale, docker0],
        subnets: vec![],
        kernel: None,
        dmi: None,
    }
}

pub(in super::super) fn office() -> HostNetwork {
    host(&["192.168.0.10", "fd00::10", "2001:db8::1"])
}

/// Docker 的默认网桥：网卡名写在网络的选项里。
pub(in super::super) fn add_default_bridge(docker: &FakeDocker) {
    let options = json!({
        "Options": {"com.docker.network.bridge.name": "docker0"},
        "IPAM": {"Config": [{"Subnet": "172.17.0.0/16", "Gateway": "172.17.0.1"}]}
    });
    docker.add_network("bridge", "", options);
}

pub(in super::super) async fn on(
    network: HostNetwork,
) -> (FakeDocker, Arc<PluginManager>, Host, tempfile::TempDir) {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let detected: Host = Arc::new(Mutex::new(Ok(network)));
    let lan = Lan::new(Detector::Fixed(detected.clone()), None);
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan));
    (docker, m, detected, dir)
}

/// 同 [`on`]，但宿主端口探测总是失败。
pub(in super::super) async fn on_with_failing_probe(
    network: HostNetwork,
    error: &str,
) -> (FakeDocker, Arc<PluginManager>, Host, tempfile::TempDir) {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let detected: Host = Arc::new(Mutex::new(Ok(network)));
    let lan = Lan::new(
        Detector::FixedListen(detected.clone(), error.to_owned()),
        None,
    );
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan));
    (docker, m, detected, dir)
}

/// Samba 式的插件：`samba` 开 445/tcp 和 137/udp，地址经变量交给它；`web` 不开局域网端口。
pub(in super::super) fn samba(extra_permissions: &str) -> String {
    package(
        "  samba:\n    image: example/samba\n    environment: {ADDRESSES: '${WONTON_LAN_ADDRESSES}'}\n  \
         web:\n    image: nginx",
        &format!(
            "  lan:\n    ports:\n      - {{service: samba, port: 445}}\n      \
             - {{service: samba, port: 137, protocol: udp}}\n  \
             permissions: [network.lan{extra_permissions}]"
        ),
    )
}

pub(in super::super) fn granted(compose: &str) -> Vec<Permission> {
    PluginPackage::parse(compose, &super::langs())
        .unwrap()
        .manifest
        .permissions
}

pub(in super::super) fn created(docker: &FakeDocker, service: &str) -> Value {
    docker
        .created(&container_name("app-test", service))
        .expect("容器已创建")
}

pub(in super::super) fn binding(ip: &str, port: &str) -> Value {
    json!([{"HostIp": ip, "HostPort": port}])
}

pub(in super::super) fn status(m: &PluginManager) -> PluginStatus {
    m.list().into_iter().next().expect("装了插件").status
}
