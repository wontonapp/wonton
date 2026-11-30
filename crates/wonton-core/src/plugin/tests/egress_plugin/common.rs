//! 共用夹具：代理和消费者清单、安装、设置更新、局域网探测器。

use super::*;

pub(crate) fn proxy_app(id: &str) -> String {
    package(
        "  proxy:\n    image: nginx",
        "  provides:\n    egress_proxy: {service: proxy, port: 7890}\n  permissions: [network.egress, egress.proxy]",
    ).replace("id: app.test", &format!("id: {id}"))
}

pub(crate) fn consumer(id: &str) -> String {
    package(
        "  web:\n    image: nginx",
        "  permissions: [network.egress]",
    )
    .replace("id: app.test", &format!("id: {id}"))
}

pub(crate) async fn install(m: &PluginManager, compose: &str) {
    let grants = PluginPackage::parse(compose, &super::langs())
        .unwrap()
        .manifest
        .permissions;
    m.install(compose, &grants, super::langs()).await.unwrap();
}

pub(crate) fn update(url: Option<&str>, use_plugin: bool, restarts: &[&str]) -> EgressProxyUpdate {
    EgressProxyUpdate {
        url: url.map(str::to_owned),
        use_plugin,
        direct_cidrs: Vec::new(),
        restarts: restarts.iter().map(|id| (*id).to_owned()).collect(),
    }
}

pub(crate) fn lan() -> Lan {
    let host: Host = Arc::new(Mutex::new(Ok(office())));
    Lan::new(Detector::Fixed(host), None)
}

pub(crate) fn starts(docker: &FakeDocker, name: &str) -> usize {
    docker
        .writes()
        .iter()
        .filter(|s| *s == &format!("POST /containers/{name}/start"))
        .count()
}

/// 代理连不上时：消费者的预览被拦，安装报 `egress_proxy_*`（坏是 `unavailable`、在等是 `waiting`）。
pub(crate) async fn assert_consumer_blocked(m: &PluginManager, langs: &Languages) {
    let app = consumer("app.out");
    let preview = m
        .preview_install(&PluginPackage::parse(&app, &super::langs()).unwrap(), langs)
        .await
        .unwrap();
    assert!(preview.blocked.is_some());
    let grants = PluginPackage::parse(&app, &super::langs())
        .unwrap()
        .manifest
        .permissions;
    assert!(
        m.install(&app, &grants, super::langs())
            .await
            .unwrap_err()
            .kind()
            .starts_with("egress_proxy")
    );
}
