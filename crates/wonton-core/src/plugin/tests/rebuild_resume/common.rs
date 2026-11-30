//! 共用的测试清单、容器名和卷名，以及把恢复重试提前到期的夹具。

use super::*;

pub(crate) fn retry_due(manager: &PluginManager, id: &super::super::PluginId) {
    let mut record = manager.store.load(id).unwrap().unwrap();
    record.lifecycle.recovery.as_mut().unwrap().next_retry_at = Some(0);
    manager.store.save(&record).unwrap();
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

pub(crate) const APP: &str = "wonton-app-test--app";
pub(crate) const VOLUME: &str = "wonton-app-test--data";

pub(crate) fn app() -> String {
    format!(
        "volumes:\n  data: {{}}\n{}",
        package(
            "  app:\n    image: nginx\n    environment: {TZ: '${TZ}'}\n    volumes: ['data:/data', '${WONTON_APP_DATA}/data:/files']",
            "  permissions: []",
        )
    )
}

pub(crate) fn upgraded(
    engine: super::super::docker::Engine,
    dir: &tempfile::TempDir,
) -> PluginManager {
    let mut manager = manager_with(engine, dir);
    manager.cfg.tz = "Asia/Shanghai".into();
    manager
}
