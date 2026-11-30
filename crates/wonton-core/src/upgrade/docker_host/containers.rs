//! 容器的查询、启停、一次性任务和挂载转换。

use bollard::container::LogOutput;
use bollard::errors::Error as BollardError;
use bollard::models::{
    ContainerCreateBody, ContainerInspectResponse, HostConfig, Mount as DockerMount,
    MountBindOptions, MountType,
};
use bollard::query_parameters::{LogsOptionsBuilder, StopContainerOptionsBuilder};
use futures_util::StreamExt;

use super::super::host::{Mount, OneShot, OneShotOutput, Result};
use super::DockerHost;
use super::errors::{bollard_message, engine_error, failed, tail};
use crate::l10n;

const STOP_SECS: i32 = 30;

impl DockerHost {
    pub(super) async fn inspect(&self, name: &str) -> Result<Option<ContainerInspectResponse>> {
        self.engine
            .inspect_container(name)
            .await
            .map_err(engine_error)
    }

    async fn output_of(&self, name: &str) -> (String, String) {
        let options = LogsOptionsBuilder::default()
            .stdout(true)
            .stderr(true)
            .build();
        let mut stream = self.engine.docker.logs(name, Some(options));
        let (mut stdout, mut stderr) = (String::new(), String::new());
        while let Some(Ok(chunk)) = stream.next().await {
            match chunk {
                LogOutput::StdOut { message } => {
                    stdout.push_str(&String::from_utf8_lossy(&message))
                }
                LogOutput::StdErr { message } => {
                    stderr.push_str(&String::from_utf8_lossy(&message))
                }
                _ => {}
            }
        }
        (stdout, tail(stderr.trim()).to_owned())
    }

    pub(super) async fn run_job(&self, job: &OneShot) -> Result<OneShotOutput> {
        self.engine
            .remove_container(&job.name)
            .await
            .map_err(engine_error)?;
        let body = ContainerCreateBody {
            image: Some(job.image.clone()),
            entrypoint: job.entrypoint.clone(),
            cmd: Some(job.cmd.clone()),
            host_config: Some(HostConfig {
                network_mode: Some("none".to_owned()),
                mounts: Some(job.mounts.iter().map(docker_mount).collect()),
                ..Default::default()
            }),
            ..Default::default()
        };
        self.engine
            .create_container(&job.name, body)
            .await
            .map_err(engine_error)?;
        self.engine
            .start_container(&job.name)
            .await
            .map_err(engine_error)?;
        // 退出码不等于 0 时 wait 接口报错，这里只等它结束，退出码另外查。
        let mut wait = self.engine.docker.wait_container(&job.name, None);
        let waited = tokio::time::timeout(job.timeout, wait.next()).await;
        drop(wait);
        if waited.is_err() {
            let message = l10n::text(
                &self.langs(),
                "upgrade-one-shot-timed-out",
                &[
                    ("name", job.name.as_str().into()),
                    ("seconds", job.timeout.as_secs().to_string().into()),
                ],
            );
            self.engine
                .remove_container(&job.name)
                .await
                .map_err(engine_error)?;
            return Err(failed(message));
        }
        let exit_code = self
            .inspect(&job.name)
            .await?
            .and_then(|c| c.state)
            .and_then(|s| s.exit_code)
            .ok_or_else(|| {
                failed(l10n::text(
                    &self.langs(),
                    "upgrade-exit-code-unknown",
                    &[("name", job.name.as_str().into())],
                ))
            })?;
        let (stdout, stderr) = self.output_of(&job.name).await;
        self.engine
            .remove_container(&job.name)
            .await
            .map_err(engine_error)?;
        Ok(OneShotOutput {
            exit_code,
            stdout,
            stderr,
        })
    }

    pub(super) async fn stop_container(&self, name: &str) -> Result<()> {
        let options = StopContainerOptionsBuilder::default().t(STOP_SECS).build();
        match self.engine.docker.stop_container(name, Some(options)).await {
            Ok(()) => Ok(()),
            // 已经停了（304）或者不存在（404）。
            Err(BollardError::DockerResponseServerError {
                status_code: 304 | 404,
                ..
            }) => Ok(()),
            Err(e) => Err(failed(bollard_message(e))),
        }
    }
}

pub(super) fn docker_mount(mount: &Mount) -> DockerMount {
    match mount {
        Mount::Bind {
            source,
            target,
            read_only,
        } => DockerMount {
            typ: Some(MountType::BIND),
            source: Some(source.display().to_string()),
            target: Some(target.display().to_string()),
            read_only: Some(*read_only),
            bind_options: Some(MountBindOptions {
                create_mountpoint: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        },
        Mount::Volume {
            name,
            target,
            read_only,
        } => DockerMount {
            typ: Some(MountType::VOLUME),
            source: Some(name.clone()),
            target: Some(target.display().to_string()),
            read_only: Some(*read_only),
            ..Default::default()
        },
    }
}
