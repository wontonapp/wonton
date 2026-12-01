//! 竞态测试共用：入口插件的 id、容器名和 Docker 屏障等待。

use super::*;

pub(super) fn entry_id() -> crate::plugin::PluginId {
    crate::plugin::PluginId::parse("io.wonton.test.entry").unwrap()
}

pub(super) fn app_container() -> String {
    crate::plugin::names::Instance::default().container(&entry_id().slug(), "app")
}

pub(super) async fn reached(hold: &crate::plugin::fake_docker::Hold) {
    tokio::time::timeout(Duration::from_secs(5), hold.reached())
        .await
        .expect("the request must reach the controlled Docker barrier");
}
