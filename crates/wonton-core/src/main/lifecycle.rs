//! 生命周期与升级配置：容器生命周期参数、升级动作落到宿主的 Docker。

use super::*;

pub(super) fn lifecycle_config(cfg: &Config, owner: Arc<OwnerStore>) -> LifecycleConfig {
    LifecycleConfig {
        public: cfg.public.clone(),
        data_dir: cfg.data_dir.clone(),
        apps_dir: cfg.apps_dir(),
        shares_dir: cfg.shares_dir(),
        relay_dir: cfg.relay_dir.clone(),
        core_container: cfg.core_container.clone(),
        tz: cfg.tz.clone(),
        puid: cfg.puid,
        pgid: cfg.pgid,
        install_timeout: cfg.install_timeout,
        owner: cfg.username.clone(),
        profile: owner,
        gateway_port: cfg.listen.port(),
        plugin_slice: cfg.plugin_slice.clone(),
        instance: cfg.instance.clone(),
    }
}

pub(super) fn upgrade_config(cfg: &Config) -> UpgradeConfig {
    UpgradeConfig {
        source: cfg.core_source.clone(),
        install_dir: cfg.install_dir.clone(),
        data_dir: cfg.data_dir.clone(),
        core_container: cfg.core_container.clone(),
        has_instance: cfg.instance != Instance::default(),
    }
}

/// 核心的一键升级（ADR-0025）：渠道来自环境变量，升级动作落到宿主上的 Docker。
pub(super) fn open_upgrades(cfg: &Config, engine: &Engine) -> Arc<Upgrades> {
    Arc::new(Upgrades::new(
        upgrade_config(cfg),
        Arc::new(DockerHost::new(
            engine.clone(),
            Box::new({
                let data_dir = cfg.data_dir.clone();
                move || wonton_core::plugin::store::read_owner_languages(&data_dir)
            }),
        )),
    ))
}
