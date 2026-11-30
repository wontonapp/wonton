//! 各行为子模块共用的夹具：测试插件包、清单解析、开关请求和装机。

use std::sync::Arc;

use serde_json::Value;

use super::super::super::fake_docker::FakeDocker;
use super::super::super::names::container_name;
use super::super::super::store::{EnabledPermission, OpenedBy};
use super::super::super::{PluginId, PluginManager, PluginPackage};
use super::super::manager::manager_with;
use super::super::package;
use crate::plugin::manifest::Permission;

pub(crate) const OFF_LOSS: &str = "  optional_permissions:\n    docker.socket:\n      off_loss: {zh: 看不到每个容器, en: No per container usage}";

pub(crate) fn id() -> PluginId {
    PluginId::parse("app.test").unwrap()
}

/// `web` 读状态变量，`agent` 挂 socket，`db` 什么都不拿。
pub(crate) fn app(permissions: &str, optional: &str) -> String {
    package(
        "  web:\n    image: nginx\n    environment: {STATE: '${WONTON_PERMISSION_DOCKER_SOCKET:-off}'}\n  \
         agent:\n    image: example/agent\n    volumes: ['/var/run/docker.sock:/var/run/docker.sock']\n  \
         db:\n    image: postgres",
        &format!("{optional}\n  permissions: [{permissions}]"),
    )
}

pub(crate) fn optional() -> String {
    app("", OFF_LOSS)
}

pub(crate) fn parsed(compose: &str) -> PluginPackage {
    PluginPackage::parse(compose, &super::langs()).unwrap()
}

pub(crate) fn granted(compose: &str) -> Vec<Permission> {
    parsed(compose).manifest.permissions
}

pub(crate) fn opened(permission: &str) -> Vec<EnabledPermission> {
    vec![EnabledPermission {
        permission: permission.parse().unwrap(),
        since: 10,
        opened_by: OpenedBy::Owner,
    }]
}

pub(crate) fn mounts(docker: &FakeDocker, service: &str) -> Value {
    let created = docker
        .created(&container_name("app-test", service))
        .expect("容器已创建");
    created["HostConfig"]["Mounts"]
        .clone()
        .as_array()
        .map(|m| Value::Array(m.clone()))
        .unwrap_or(Value::Null)
}

pub(crate) fn has_socket(docker: &FakeDocker, service: &str) -> bool {
    mounts(docker, service)
        .as_array()
        .is_some_and(|list| list.iter().any(|m| m["Source"] == "/var/run/docker.sock"))
}

pub(crate) async fn installed(
    package: &PluginPackage,
    enabled: &[EnabledPermission],
) -> (FakeDocker, Arc<PluginManager>, tempfile::TempDir) {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir));
    m.install_user_enabled(
        package.clone(),
        &package.manifest.permissions,
        enabled,
        false,
        &[],
        Default::default(),
        super::langs(),
    )
    .await
    .unwrap();
    (docker, m, dir)
}
