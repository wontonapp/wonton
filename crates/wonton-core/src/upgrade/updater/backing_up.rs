//! 备份：算要备份的卷有多大、腾出空间、停用着这些卷的服务、把文件和数据拷进备份目录。
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use wonton_protocol::{CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase};

use super::super::CORE_SERVICE;
use super::super::backup::{self, compose_volume, volume_mount};
use super::super::host::{Mount, OneShot};
use super::fail::Halt;
use super::{QUICK_JOB, SPACE_MARGIN_PERCENT, Updater, halt};

impl Updater<'_> {
    /// 总时限还剩多少：从进入 `backing_up` 算到 `starting` 结束。
    pub(super) fn window_left(&self) -> Result<u64, Halt> {
        let left = self.state.phase_limit_at().saturating_sub(self.host.now());
        if left == 0 {
            return Err(halt(
                Failure::TimedOut,
                self.msg("upgrade-window-exceeded", &[]),
            ));
        }
        Ok(left)
    }

    fn backup_key(&self) -> String {
        let from = &self.state.from;
        from.digest
            .clone()
            .unwrap_or_else(|| from.image.replace('/', "_"))
    }

    pub(super) async fn backing_up(&mut self) -> Result<(), Halt> {
        self.window_left()?;
        let volumes = self.volume_sizes().await?;
        self.make_room(volumes.iter().map(|(_, size)| size).sum())
            .await?;
        self.stop_services_for_backup().await?;
        let dir = backup::create_dir(&self.layout, &self.backup_key(), &self.state.id)?;
        let limit = self.state.phase_limit_at();
        let expired = || self.host.now() > limit;
        backup::copy_files(&self.layout, &dir, &expired).map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-backup-failed",
                    &[("error", format!("{e:#}").into())],
                ),
            )
        })?;
        for (volume, _) in &volumes {
            self.back_up_volume(volume, &dir).await?;
        }
        backup::mark_complete(&dir)?;
        self.state.backup_dir = Some(dir);
        self.enter(Phase::Switching)?;
        Ok(())
    }

    /// 这一版声明会迁移的卷和它们的大小。
    async fn volume_sizes(&self) -> Result<Vec<(String, u64)>, Halt> {
        let mut sizes = Vec::new();
        for volume in &self.state.migrates {
            let job = OneShot {
                name: "wonton-updater-volume-size".to_owned(),
                image: self.state.from.image.clone(),
                entrypoint: Some(vec!["du".to_owned()]),
                cmd: vec!["-sb".to_owned(), "/volume".to_owned()],
                mounts: vec![volume_mount(volume, true)],
                timeout: QUICK_JOB,
            };
            let output = self.host.run_once(&job).await.map_err(|e| {
                halt(
                    Failure::Upstream,
                    self.msg(
                        "upgrade-volume-size-failed",
                        &[("volume", volume.into()), ("error", e.to_string().into())],
                    ),
                )
            })?;
            let size = output
                .stdout
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok());
            let size = size.ok_or_else(|| {
                halt(
                    Failure::Upstream,
                    self.msg(
                        "upgrade-volume-size-unknown",
                        &[
                            ("volume", volume.into()),
                            ("error", output.stderr.as_str().into()),
                        ],
                    ),
                )
            })?;
            sizes.push((volume.clone(), size));
        }
        Ok(sizes)
    }

    /// 放得下才删旧备份；放不下什么都不删。
    async fn make_room(&self, volumes: u64) -> Result<(), Halt> {
        let size = backup::files_size(&self.layout)? + volumes;
        let needed = size + size / 100 * SPACE_MARGIN_PERCENT;
        let free = self.host.free_bytes(&self.layout.core_dir()).map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-disk-space-failed",
                    &[("error", e.to_string().into())],
                ),
            )
        })?;
        let (old, old_size) = backup::deletable(&self.layout)?;
        if free + old_size < needed {
            let message = self.msg(
                "upgrade-backup-no-space",
                &[
                    ("needed", needed.to_string().into()),
                    ("free", free.to_string().into()),
                    ("old", old_size.to_string().into()),
                ],
            );
            return Err(halt(Failure::NoSpace, message));
        }
        backup::remove_all(&old)?;
        Ok(())
    }

    /// 停 `core` 和用着要备份的卷的服务。
    async fn stop_services_for_backup(&self) -> Result<(), Halt> {
        let containers = self.containers().await?;
        for container in containers.iter().filter(|c| {
            c.service == CORE_SERVICE
                || self
                    .state
                    .migrates
                    .iter()
                    .any(|v| c.volumes.contains(&compose_volume(v)))
        }) {
            self.host.stop(&container.name).await.map_err(|e| {
                halt(
                    Failure::Upstream,
                    self.msg(
                        "upgrade-stop-service-failed",
                        &[
                            ("service", container.service.as_str().into()),
                            ("error", e.to_string().into()),
                        ],
                    ),
                )
            })?;
        }
        Ok(())
    }

    async fn back_up_volume(&self, volume: &str, dir: &std::path::Path) -> Result<(), Halt> {
        let target = dir.join(backup::VOLUMES).join(volume);
        fs::create_dir_all(&target).with_context(|| format!("建立 {}", target.display()))?;
        let left = self.window_left()?;
        // 用当前镜像跑：升级器容器里挂不上卷。
        let job = OneShot {
            name: "wonton-updater-volume-copy".to_owned(),
            image: self.state.from.image.clone(),
            entrypoint: Some(vec!["cp".to_owned()]),
            cmd: vec![
                "-a".to_owned(),
                "/volume/.".to_owned(),
                "/backup/".to_owned(),
            ],
            mounts: vec![
                volume_mount(volume, true),
                Mount::Bind {
                    source: target,
                    target: PathBuf::from("/backup"),
                    read_only: false,
                },
            ],
            timeout: Duration::from_secs(left),
        };
        let output = self.host.run_once(&job).await.map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-backup-volume-failed",
                    &[("volume", volume.into()), ("error", e.to_string().into())],
                ),
            )
        })?;
        if output.exit_code != 0 {
            let message = self.msg(
                "upgrade-backup-volume-failed",
                &[
                    ("volume", volume.into()),
                    ("error", output.stderr.as_str().into()),
                ],
            );
            return Err(halt(Failure::Upstream, message));
        }
        Ok(())
    }
}
