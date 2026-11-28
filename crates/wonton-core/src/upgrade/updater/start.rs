//! 启动新版本：准备组件、`up`、核对核心容器真的跑在目标镜像上。
use std::time::Duration;

use wonton_protocol::{CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase};

use super::super::CORE_SERVICE;
use super::super::components;
use super::fail::Halt;
use super::{UP_WAIT, Updater, halt};

impl Updater<'_> {
    pub(super) async fn starting(&mut self) -> Result<(), Halt> {
        let left = self.window_left()?;
        if self.resumed {
            self.switch_image().await?;
        }
        let target = self.state.to.image.clone();
        components::prepare(self.host, &target, &self.langs)
            .await
            .map_err(|e| {
                halt(
                    Failure::Upstream,
                    self.msg(
                        "upgrade-components-failed",
                        &[("target", "new".into()), ("error", e.to_string().into())],
                    ),
                )
            })?;
        self.up(left).await?;
        self.verify_core_image(&target, None).await?;
        self.enter(Phase::Observing)?;
        Ok(())
    }

    pub(super) async fn up(&self, left: u64) -> Result<(), Halt> {
        let wait = Duration::from_secs(UP_WAIT.min(left));
        self.host
            .compose_up(&self.layout.install_dir, wait)
            .await
            .map_err(|e| {
                halt(
                    Failure::Unhealthy,
                    self.msg("upgrade-up-failed", &[("error", e.to_string().into())]),
                )
            })
    }

    /// 容器必须真的跑在 `image` 上：引用会被移走，比的是移不走的镜像 ID。`expected_id` 是升级开始时记下的实际镜像；
    /// 没有（旧版本写的状态文件）时按引用查本机镜像。
    pub(super) async fn verify_core_image(
        &self,
        image: &str,
        expected_id: Option<&str>,
    ) -> Result<(), Halt> {
        let expected = match expected_id {
            Some(id) => id.to_owned(),
            None => self.local_image_id(image).await?,
        };
        let containers = self.containers().await?;
        match containers.iter().find(|c| c.service == CORE_SERVICE) {
            Some(core) if core.image_id == expected => Ok(()),
            Some(core) => Err(halt(
                Failure::Unhealthy,
                self.msg(
                    "upgrade-core-image-wrong",
                    &[
                        ("actual", core.image.as_str().into()),
                        ("actual_id", core.image_id.as_str().into()),
                        ("image", image.into()),
                        ("image_id", expected.as_str().into()),
                    ],
                ),
            )),
            None => Err(halt(
                Failure::Unhealthy,
                self.msg("upgrade-core-container-missing", &[]),
            )),
        }
    }

    async fn local_image_id(&self, image: &str) -> Result<String, Halt> {
        let info = self.host.image(image).await.map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-inspect-image-failed",
                    &[("image", image.into()), ("error", e.to_string().into())],
                ),
            )
        })?;
        info.map(|info| info.id).ok_or_else(|| {
            halt(
                Failure::Unhealthy,
                self.msg("upgrade-no-image", &[("image", image.into())]),
            )
        })
    }
}
