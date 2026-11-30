//! 把 [`Host`] 的方法接到各职责模块上。

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bollard::errors::Error as BollardError;
use bollard::models::{ContainerUpdateBody, RestartPolicy, RestartPolicyNameEnum};
use futures_util::future::BoxFuture;

use super::super::host::{
    Component, ContainerInfo, Host, ImageInfo, OneShot, OneShotOutput, Progress, Result,
    ServiceContainer, UpdaterSpec,
};
use super::DockerHost;
use super::compose::{COMPOSE_DOWN, COMPOSE_GRACE};
use super::errors::{bollard_message, engine_error, failed};
use crate::l10n;

impl Host for DockerHost {
    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'_, ()> {
        Box::pin(tokio::time::sleep(duration))
    }

    fn free_bytes(&self, path: &Path) -> Result<u64> {
        let stats = rustix::fs::statvfs(path).map_err(|e| {
            failed(l10n::text(
                &self.langs(),
                "upgrade-free-space-failed",
                &[
                    ("path", path.display().to_string().into()),
                    ("error", e.to_string().into()),
                ],
            ))
        })?;
        Ok(stats.f_bavail.saturating_mul(stats.f_frsize.max(1)))
    }

    fn image<'a>(&'a self, reference: &'a str) -> BoxFuture<'a, Result<Option<ImageInfo>>> {
        Box::pin(async move {
            match self.engine.docker.inspect_image(reference).await {
                Ok(info) => Ok(Some(ImageInfo {
                    id: info.id.unwrap_or_default(),
                    repo_digests: info.repo_digests.unwrap_or_default(),
                    labels: info.config.and_then(|c| c.labels).unwrap_or_default(),
                    size: info.size.unwrap_or(0).max(0) as u64,
                })),
                Err(BollardError::DockerResponseServerError {
                    status_code: 404, ..
                }) => Ok(None),
                // containerd 存储里，索引对同一架构列了几个变体（Tuwunel 的 amd64、amd64/v2、amd64/v3），本机只有别的变体时，
                // 这个接口回 200，但 Config 和 RootFS 是空的，bollard 解析失败（实测 Docker 29.7.2、bollard 0.21.1）。
                // 容器照样起得来，不用为此多拉一次。这样的只有系统服务的镜像，它们只查在不在。
                Err(BollardError::JsonDataError { .. }) => Ok(Some(ImageInfo::default())),
                Err(e) => Err(failed(bollard_message(e))),
            }
        })
    }

    fn registry_digest<'a>(&'a self, source: &'a str) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            let inspected = self
                .engine
                .docker
                .inspect_registry_image(source, None)
                .await
                .map_err(|e| failed(bollard_message(e)))?;
            inspected.descriptor.digest.ok_or_else(|| {
                failed(l10n::text(
                    &self.langs(),
                    "upgrade-registry-digest-missing",
                    &[("source", source.into())],
                ))
            })
        })
    }

    fn pull<'a>(
        &'a self,
        image: &'a str,
        progress: &'a (dyn Fn(Progress) + Send + Sync),
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.pull_image(image, progress))
    }

    fn remove_image<'a>(&'a self, image: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            // 不强删：还有容器用着它时 Docker 拒绝，这正是想要的。
            let options = bollard::query_parameters::RemoveImageOptionsBuilder::default().build();
            match self
                .engine
                .docker
                .remove_image(image, Some(options), None)
                .await
            {
                Ok(_)
                | Err(BollardError::DockerResponseServerError {
                    status_code: 404, ..
                }) => Ok(()),
                Err(e) => Err(failed(bollard_message(e))),
            }
        })
    }

    fn run_once<'a>(&'a self, job: &'a OneShot) -> BoxFuture<'a, Result<OneShotOutput>> {
        Box::pin(self.run_job(job))
    }

    fn project_containers<'a>(
        &'a self,
        project: &'a str,
    ) -> BoxFuture<'a, Result<Vec<ServiceContainer>>> {
        Box::pin(self.list_project(project))
    }

    fn components(&self) -> BoxFuture<'_, Result<Vec<Component>>> {
        Box::pin(self.list_components())
    }

    fn stop<'a>(&'a self, container: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.stop_container(container))
    }

    fn remove_container<'a>(&'a self, container: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            self.engine
                .remove_container(container)
                .await
                .map_err(engine_error)
        })
    }

    fn compose_up<'a>(
        &'a self,
        install_dir: &'a Path,
        wait: Duration,
    ) -> BoxFuture<'a, Result<()>> {
        let args = vec![
            "-f".to_owned(),
            install_dir.join("compose.yaml").display().to_string(),
            "up".to_owned(),
            "-d".to_owned(),
            "--wait".to_owned(),
            "--wait-timeout".to_owned(),
            wait.as_secs().to_string(),
            "--remove-orphans".to_owned(),
        ];
        Box::pin(async move { self.compose(&args, wait + COMPOSE_GRACE).await })
    }

    fn compose_down<'a>(&'a self, project: &'a str) -> BoxFuture<'a, Result<()>> {
        let args = vec!["-p".to_owned(), project.to_owned(), "down".to_owned()];
        Box::pin(async move { self.compose(&args, COMPOSE_DOWN).await })
    }

    fn container<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<Option<ContainerInfo>>> {
        Box::pin(async move {
            let Some(info) = self.inspect(name).await? else {
                return Ok(None);
            };
            let state = info.state.unwrap_or_default();
            let policy = info
                .host_config
                .and_then(|h| h.restart_policy)
                .and_then(|p| p.name);
            Ok(Some(ContainerInfo {
                image_id: info.image.unwrap_or_default(),
                config_image: info.config.and_then(|c| c.image).unwrap_or_default(),
                running: state.running.unwrap_or(false) || state.restarting.unwrap_or(false),
                restart_disabled: matches!(
                    policy,
                    None | Some(RestartPolicyNameEnum::EMPTY | RestartPolicyNameEnum::NO)
                ),
            }))
        })
    }

    fn disable_restart<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let body = ContainerUpdateBody {
                restart_policy: Some(RestartPolicy {
                    name: Some(RestartPolicyNameEnum::NO),
                    maximum_retry_count: None,
                }),
                ..Default::default()
            };
            self.engine
                .docker
                .update_container(name, body)
                .await
                .map_err(|e| failed(bollard_message(e)))
        })
    }

    fn start_updater<'a>(&'a self, spec: &'a UpdaterSpec) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.create_updater(spec))
    }
}
