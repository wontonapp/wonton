//! 宿主网络的服务：那里解析不了出口别名，代进去出口容器在插件网络里的地址；地址还没定下来时不写代理。

use super::*;

/// 宿主网络里解析不了 `egress.wonton.internal`：那里写出口容器在插件网络里的地址，别的服务照旧写别名。
#[test]
fn host_networked_services_get_the_egress_address_instead_of_the_alias() {
    let host = "http://192.0.10.125:3128";
    let compose = package(
        "  web:\n    image: nginx\n  \
         esp:\n    image: esphome/esphome\n    network_mode: host\n    environment:\n      \
         CUSTOM: ${WONTON_PROXY_URL}\n  \
         sealed:\n    image: busybox\n    network_mode: none",
        "  permissions: [network.egress, network.host]",
    );
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let mut ctx = dry_run_context(&package);
    ctx.egress = Some(EgressVars {
        host_proxy: Some(host.to_owned()),
    });
    let plan = render(&package, &ctx, &super::langs()).unwrap();

    for name in ["HTTP_PROXY", "http_proxy"] {
        let esp = super::env_of(service(&plan, "esp"));
        assert!(esp.contains(&format!("{name}={host}")), "{esp:?}");
        let web = super::env_of(service(&plan, "web"));
        assert!(web.contains(&format!("{name}={PROXY_URL}")), "{web:?}");
    }
    // 有自己代理设置的程序用的变量也跟着换成能用的地址（`CUSTOM` 引用了它，所以有值）。
    let esp = super::env_of(service(&plan, "esp"));
    assert!(esp.contains(&format!("CUSTOM={host}")), "{esp:?}");
    let sealed = super::env_of(service(&plan, "sealed"));
    assert!(
        !sealed.iter().any(|line| line.contains("HTTP_PROXY")),
        "{sealed:?}"
    );
}

/// 地址还没定下来（第一次渲染）时宿主网络的服务不写代理变量，别写出一个连不上的代理。
#[test]
fn host_networked_services_without_a_known_address_get_no_proxy() {
    let compose = package(
        "  esp:\n    image: esphome/esphome\n    network_mode: host",
        "  permissions: [network.egress, network.host]",
    );
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let (_, plan) = with_proxy(&package);
    let esp = super::env_of(service(&plan, "esp"));
    assert!(
        !esp.iter().any(|line| line.contains("HTTP_PROXY")),
        "{esp:?}"
    );
}
