//! 拉升级要用的镜像：目标镜像、新版声明的组件镜像，以及回滚要用的镜像清单。
use anyhow::Context;
use wonton_protocol::{CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase};

use super::super::compose_images;
use super::POLL;
use super::Updater;
use super::fail::{Halt, halt};

impl Updater<'_> {
    pub(super) async fn pulling(&mut self) -> Result<(), Halt> {
        self.check_canceled()?;
        let target = self.state.to.image.clone();
        self.ensure_image(&target).await?;
        let listed = self
            .run_once(
                "wonton-updater-images",
                &target,
                &["compose-images"],
                Vec::new(),
            )
            .await?;
        if listed.exit_code != 0 {
            let message = self.msg(
                "upgrade-list-images-failed",
                &[
                    ("image", target.as_str().into()),
                    ("error", listed.stderr.as_str().into()),
                ],
            );
            return Err(halt(Failure::Upstream, message));
        }
        for image in listed.stdout.lines().filter(|l| !l.trim().is_empty()) {
            self.ensure_image(image.trim()).await?;
        }
        // 升级器就是旧版本：旧版本要用的镜像写在它自己的 compose 文件里。
        let mut rollback = compose_images::images(crate::install::COMPOSE)
            .context("解析这个版本的 compose 文件")?;
        rollback.push(self.state.from.image.clone());
        self.state.rollback_images = rollback;
        // 查完立刻写：之后才来的取消已经晚了。
        self.check_canceled()?;
        self.enter(Phase::BackingUp)?;
        Ok(())
    }

    /// 本机没有就拉。拉取时查取消和时限。
    async fn ensure_image(&self, image: &str) -> Result<(), Halt> {
        let present = self.host.image(image).await.map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-inspect-image-failed",
                    &[("image", image.into()), ("error", e.to_string().into())],
                ),
            )
        })?;
        if present.is_some() {
            return Ok(());
        }
        let limit = self.state.phase_limit_at();
        let ignore = |_| {};
        let mut pull = self.host.pull(image, &ignore);
        loop {
            tokio::select! {
                biased;
                pulled = &mut pull => {
                    return pulled.map_err(|e| halt(
                        Failure::RegistryUnavailable,
                        self.msg(
                            "upgrade-pull-image-failed",
                            &[("image", image.into()), ("error", e.to_string().into())],
                        ),
                    ));
                }
                () = self.host.sleep(POLL) => {
                    self.check_canceled()?;
                    if self.host.now() > limit {
                        return Err(halt(
                            Failure::TimedOut,
                            self.msg("upgrade-pull-image-timed-out", &[("image", image.into())]),
                        ));
                    }
                }
            }
        }
    }
}
