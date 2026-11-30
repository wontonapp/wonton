//! 建升级器容器。

use bollard::models::{ContainerCreateBody, HostConfig, RestartPolicy, RestartPolicyNameEnum};

use super::super::UPDATER_CONTAINER;
use super::super::host::{Result, UpdaterSpec};
use super::DockerHost;
use super::containers::docker_mount;
use super::errors::engine_error;

impl DockerHost {
    pub(super) async fn create_updater(&self, spec: &UpdaterSpec) -> Result<()> {
        let body = ContainerCreateBody {
            image: Some(spec.image_id.clone()),
            cmd: Some(spec.cmd.clone()),
            host_config: Some(HostConfig {
                network_mode: Some("none".to_owned()),
                mounts: Some(spec.mounts.iter().map(docker_mount).collect()),
                restart_policy: Some(RestartPolicy {
                    name: Some(RestartPolicyNameEnum::UNLESS_STOPPED),
                    maximum_retry_count: None,
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        self.engine
            .create_container(UPDATER_CONTAINER, body)
            .await
            .map_err(engine_error)?;
        self.engine
            .start_container(UPDATER_CONTAINER)
            .await
            .map_err(engine_error)
    }
}
