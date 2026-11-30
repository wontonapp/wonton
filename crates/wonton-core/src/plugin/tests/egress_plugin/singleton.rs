//! 出口代理全机只有一个：并发的安装只成一个，另一个报冲突。

use super::*;

#[tokio::test]
async fn egress_plugin_singleton_reserves_even_during_concurrent_installs() {
    let (_, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    let first = proxy_app("app.first");
    let second = proxy_app("app.second");
    let grants = PluginPackage::parse(&first, &super::langs())
        .unwrap()
        .manifest
        .permissions;
    let (a, b) = tokio::join!(
        m.install(&first, &grants, super::langs()),
        m.install(&second, &grants, super::langs())
    );
    let error = match (a, b) {
        (Ok(_), Err(e)) | (Err(e), Ok(_)) => e,
        result => panic!("只应装上一个代理插件：{result:?}"),
    };
    assert_eq!(error.kind(), "conflict");
    assert_eq!(m.list().len(), 1);
}
