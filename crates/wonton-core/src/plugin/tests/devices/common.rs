//! 各行为子模块共用的夹具：一个串口/USB/硬盘服务齐备的清单、三类的权限、解析、带串口和两块盘的假宿主。

use serde_json::Value;

use super::super::super::PluginManager;
use super::super::super::fake_docker::FakeDocker;
use super::super::super::gpu::fake_host::FakeHost;
use super::super::super::manifest::Permission;
use super::super::super::names::container_name;
use super::super::super::package::PluginPackage;
use super::super::manager::manager_with;

/// 一个串口服务、一个 USB 服务和一个读 SMART 的硬盘服务。
pub(crate) fn plugin(extra: &str) -> String {
    super::package(
        "  zigbee: {image: example/zigbee2mqtt}\n  scan: {image: example/scanservjs}\n  smart: {image: example/scrutiny}",
        &format!(
            "  permissions: [devices.serial, devices.usb, devices.disk]\n  \
             devices:\n    serial:\n      - {{service: zigbee, target: /dev/zigbee}}\n    usb:\n      - {{service: scan}}\n    \
             disk:\n      - {{service: smart}}\n{extra}"
        ),
    )
}

pub(crate) fn granted() -> Vec<Permission> {
    ["devices.serial", "devices.usb", "devices.disk"]
        .iter()
        .map(|p| p.parse().unwrap())
        .collect()
}

pub(crate) fn parse(source: &str) -> Result<PluginPackage, String> {
    PluginPackage::parse(source, &super::langs()).map_err(|e| e.to_string())
}

pub(crate) fn device_host() -> FakeHost {
    let host = FakeHost::empty();
    host.serial("usb-FTDI-if00-port0", "ttyUSB0");
    host.usb();
    host.udev();
    host.disk("sda", "ata-WDC_WD10", "wwn-0x5000", "WDC WD10", "S1", "8:0");
    host.disk(
        "sdb",
        "ata-Samsung_SSD",
        "wwn-0x5001",
        "Samsung SSD",
        "S2",
        "8:16",
    );
    host
}

pub(crate) fn host_config(docker: &FakeDocker, service: &str) -> Value {
    docker
        .created(&container_name("app-test", service))
        .expect("容器已创建")["HostConfig"]
        .clone()
}

pub(crate) async fn on_host(host: &FakeHost) -> (FakeDocker, PluginManager, tempfile::TempDir) {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    host.mounts(&[(dir.path().to_str().unwrap(), "8:0")]);
    let m = manager_with(engine, &dir).with_host(host.paths());
    (docker, m, dir)
}
