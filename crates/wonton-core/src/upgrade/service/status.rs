//! 正在运行的核心和升级状态：`status` 接口读的就是这里。

use wonton_protocol::{CoreUpgradeStatus, CoreVersion};

use super::super::check::{channel, version_of};
use super::super::state::{self, UpgradeState};
use super::{Running, UpgradeError, Upgrades};
use crate::l10n;
use crate::plugin::languages::Languages;

impl Upgrades {
    pub(in crate::upgrade) async fn running(
        &self,
        langs: &Languages,
    ) -> Result<Running, UpgradeError> {
        if let Some(running) = self.running.get() {
            return Ok(running.clone());
        }
        let Some(name) = self.config.core_container.as_deref() else {
            return Err(UpgradeError::NotReady(l10n::text(
                langs,
                "upgrade-not-in-container",
                &[],
            )));
        };
        let container = self.host.container(name).await?.ok_or_else(|| {
            UpgradeError::Upstream(l10n::text(
                langs,
                "upgrade-container-missing",
                &[("name", name.into())],
            ))
        })?;
        let info = self.host.image(&container.image_id).await?.ok_or_else(|| {
            UpgradeError::Upstream(l10n::text(
                langs,
                "upgrade-image-missing",
                &[("image", container.image_id.as_str().into())],
            ))
        })?;
        let digest = match container.config_image.split_once('@') {
            Some((_, digest)) => Some(digest.to_owned()),
            None => info
                .repo_digests
                .first()
                .and_then(|r| r.split_once('@').map(|(_, digest)| digest.to_owned())),
        };
        let running = Running {
            image_id: container.image_id,
            config_image: container.config_image,
            digest,
            version: version_of(&info),
            size: info.size,
        };
        Ok(self.running.get_or_init(|| running).clone())
    }

    /// 这台核心的版本号，就是升级接口报的那个。不在容器里、镜像没有版本号时为空。
    pub async fn running_version(&self) -> Option<String> {
        self.running(&self.owner_languages()).await.ok()?.version
    }

    pub(super) fn read_state(
        &self,
        langs: &Languages,
    ) -> Result<Option<UpgradeState>, UpgradeError> {
        state::load(&self.layout().state_path(), langs).map_err(UpgradeError::Storage)
    }

    pub async fn status(&self, langs: &Languages) -> Result<CoreUpgradeStatus, UpgradeError> {
        let current = match self.running(langs).await {
            Ok(running) => CoreVersion {
                version: running.version,
                digest: running.digest,
            },
            Err(UpgradeError::NotReady(_)) => CoreVersion {
                version: None,
                digest: None,
            },
            Err(e) => return Err(e),
        };
        let channel = self.config.source.as_deref().and_then(channel);
        let now = self.host.now();
        Ok(CoreUpgradeStatus {
            current,
            channel: channel.map(|(_, tag)| tag.to_owned()),
            check: self.current_check(),
            run: self.read_state(langs)?.map(|last| last.run(now, langs)),
        })
    }
}
