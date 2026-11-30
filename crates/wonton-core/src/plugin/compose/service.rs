//! 一个 compose 服务及其拉取策略。

use serde::Deserialize;

use super::{
    ConfigRef, DependCondition, DependsOn, DeviceEntry, Healthcheck, KeyValues, NetworkMode,
    Scalar, StringOrList, VolumeEntry,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PullPolicy {
    Always,
    #[default]
    Missing,
    Never,
}

/// 一个 compose 服务。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub image: String,
    #[serde(default)]
    pub command: Option<StringOrList>,
    #[serde(default)]
    pub entrypoint: Option<StringOrList>,
    #[serde(default)]
    pub environment: Option<KeyValues>,
    #[serde(default)]
    pub volumes: Vec<VolumeEntry>,
    #[serde(default)]
    pub configs: Vec<ConfigRef>,
    #[serde(default)]
    pub restart: Option<String>,
    #[serde(default)]
    pub healthcheck: Option<Healthcheck>,
    #[serde(default)]
    pub depends_on: Option<DependsOn>,
    #[serde(default)]
    pub user: Option<Scalar>,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default)]
    pub labels: Option<KeyValues>,
    #[serde(default)]
    pub hostname: Option<String>,
    #[serde(default)]
    pub expose: Vec<Scalar>,
    #[serde(default)]
    pub init: Option<bool>,
    #[serde(default)]
    pub read_only: Option<bool>,
    #[serde(default)]
    pub shm_size: Option<Scalar>,
    #[serde(default)]
    pub mem_limit: Option<Scalar>,
    #[serde(default)]
    pub mem_reservation: Option<Scalar>,
    #[serde(default)]
    pub cpus: Option<Scalar>,
    #[serde(default)]
    pub cpu_shares: Option<Scalar>,
    #[serde(default)]
    pub pids_limit: Option<Scalar>,
    #[serde(default)]
    pub tmpfs: Option<StringOrList>,
    #[serde(default)]
    pub stop_signal: Option<String>,
    #[serde(default)]
    pub stop_grace_period: Option<String>,
    #[serde(default)]
    pub pull_policy: PullPolicy,
    #[serde(default)]
    pub network_mode: Option<NetworkMode>,
    #[serde(default)]
    pub cap_add: Vec<String>,
    #[serde(default)]
    pub cap_drop: Vec<String>,
    #[serde(default)]
    pub devices: Vec<DeviceEntry>,
    #[serde(default)]
    pub pid: Option<String>,
    #[serde(default)]
    pub ipc: Option<String>,
    #[serde(default)]
    pub security_opt: Vec<String>,
    #[serde(default)]
    pub privileged: Option<bool>,
}

impl Service {
    pub(in crate::plugin) fn dependencies(&self) -> Vec<(String, DependCondition)> {
        let mut dependencies = self
            .depends_on
            .as_ref()
            .map(DependsOn::entries)
            .unwrap_or_default();
        if let Some(NetworkMode::Service(target)) = &self.network_mode {
            super::super::network_mode::add_dependency(&mut dependencies, target);
        }
        dependencies
    }
}
