//! 拔插：串口不在了插件标为异常但容器不停，插回稳定后只重启拿到它的那个服务。

use std::time::Duration;

use super::super::super::device::watch::STABLE;

use super::common::*;

#[tokio::test]
async fn an_unplugged_serial_marks_the_plugin_and_a_replug_restarts_only_that_service() {
    let host = device_host();
    host.serial("usb-other", "ttyUSB1");
    let (docker, m, _dir) = on_host(&host).await;
    let id = super::super::super::manifest::PluginId::parse("app.test").unwrap();
    let devices = vec![
        "serial:0:/dev/serial/by-id/usb-FTDI-if00-port0".to_owned(),
        "serial:1:/dev/serial/by-id/usb-other".to_owned(),
    ];
    let source = plugin("").replace(
        "- {service: zigbee, target: /dev/zigbee}",
        "- {service: zigbee, target: /dev/zigbee}\n      - {service: scan, target: /dev/other}",
    );
    m.install_with_devices(&source, &granted(), &devices, super::langs())
        .await
        .unwrap();
    let detail = m.installed_detail(&id, &super::langs()).unwrap();
    assert!(detail.problems.is_empty());

    // 拔掉：设备不在，插件标为异常，容器不停。
    std::fs::remove_file(host.dev().join("serial/by-id/usb-FTDI-if00-port0")).unwrap();
    m.device_pass().await.unwrap();
    assert!(matches!(
        m.installed_detail(&id, &super::langs())
            .unwrap()
            .installed
            .unwrap()
            .status,
        wonton_protocol::PluginState::Degraded { .. }
    ));
    let detail = m.installed_detail(&id, &super::langs()).unwrap();
    assert_eq!(
        detail.problems[0].reason,
        wonton_protocol::PluginFailure::DeviceUnavailable
    );

    // 插回来：稳定 2 秒后只重启拿到它的那个服务。
    host.serial("usb-FTDI-if00-port0", "ttyUSB0");
    m.device_pass().await.unwrap();
    tokio::time::sleep(STABLE + Duration::from_millis(200)).await;
    m.device_pass().await.unwrap();
    assert!(matches!(
        m.installed_detail(&id, &super::langs())
            .unwrap()
            .installed
            .unwrap()
            .status,
        wonton_protocol::PluginState::Running { .. }
    ));
    let writes = docker.writes();
    assert!(
        writes.contains(&"POST /containers/wonton-app-test--zigbee/restart".to_owned()),
        "{writes:?}"
    );
    assert!(
        !writes.iter().any(|w| w.contains("--scan/restart")),
        "{writes:?}"
    );
}
