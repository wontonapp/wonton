//! 发起和取消升级：写好状态文件，拉起一次性的升级器。

use wonton_protocol::{CoreUpgradeCheck, CoreUpgradeFailure as Failure, CoreUpgradeStatus};

use super::super::UPDATER_CONTAINER;
use super::super::check::channel;
use super::super::host::{Mount, UpdaterSpec};
use super::super::state::{self, ImageRef, Outcome, UpgradeState, problem};
use super::{Running, UpgradeError, Upgrades};
use crate::l10n;
use crate::plugin::languages::Languages;

impl Upgrades {
    /// 发起升级。`digest` 是主人确认的版本。
    pub async fn start(
        &self,
        digest: &str,
        langs: &Languages,
    ) -> Result<CoreUpgradeStatus, UpgradeError> {
        if !self.config.is_installed() {
            return Err(UpgradeError::NotReady(l10n::text(
                langs,
                "upgrade-not-installed",
                &[],
            )));
        }
        let _serial = self.starting.lock().await;
        self.supervise().await;
        let last = self.read_state(langs)?;
        if last.as_ref().is_some_and(|s| !s.is_ended()) {
            return Err(UpgradeError::Busy(l10n::text(langs, "upgrade-busy", &[])));
        }
        let offer = match self.current_check() {
            CoreUpgradeCheck::Ready { offer } if offer.digest == digest => offer,
            CoreUpgradeCheck::Ready { .. } | CoreUpgradeCheck::UpToDate => {
                return Err(UpgradeError::Changed(l10n::text(
                    langs,
                    "upgrade-channel-changed",
                    &[],
                )));
            }
            CoreUpgradeCheck::Downloading { digest: new, .. }
            | CoreUpgradeCheck::DownloadFailed { digest: new, .. }
                if new != digest =>
            {
                return Err(UpgradeError::Changed(l10n::text(
                    langs,
                    "upgrade-channel-changed",
                    &[],
                )));
            }
            _ => {
                return Err(UpgradeError::NotReady(l10n::text(
                    langs,
                    "upgrade-not-downloaded",
                    &[],
                )));
            }
        };
        let running = self.running(langs).await?;
        let (repository, _) = self
            .config
            .source
            .as_deref()
            .and_then(channel)
            .ok_or_else(|| UpgradeError::NotReady(l10n::text(langs, "upgrade-pinned", &[])))?;
        let mut fresh = UpgradeState::new(
            crate::secret::random_token(),
            ImageRef {
                image: running.config_image.clone(),
                digest: running.digest.clone(),
                version: running.version.clone(),
                image_id: Some(running.image_id.clone()),
            },
            ImageRef {
                image: format!("{repository}@{}", offer.digest),
                digest: Some(offer.digest.clone()),
                version: offer.version.clone(),
                image_id: None,
            },
            offer.migrates.clone(),
            self.host.now(),
        );
        fresh.stale_images = last.map(|s| s.rollback_images).unwrap_or_default();
        self.launch(fresh, &running, langs).await?;
        self.status(langs).await
    }

    async fn launch(
        &self,
        mut fresh: UpgradeState,
        running: &Running,
        langs: &Languages,
    ) -> Result<(), UpgradeError> {
        let layout = self.layout();
        self.host.remove_container(UPDATER_CONTAINER).await?;
        self.remove_cancel_markers();
        state::save(&layout.state_path(), &fresh, langs).map_err(UpgradeError::Storage)?;
        let spec = UpdaterSpec {
            image_id: running.image_id.clone(),
            cmd: vec![
                "updater".to_owned(),
                layout.install_dir.display().to_string(),
                layout.data_dir.display().to_string(),
            ],
            mounts: vec![
                Mount::same_path(std::path::Path::new("/var/run/docker.sock"), false),
                Mount::same_path(&layout.install_dir, false),
                Mount::same_path(&layout.core_dir(), false),
            ],
        };
        if let Err(e) = self.host.start_updater(&spec).await {
            // 什么都没动：如实写成失败，这条路也有结果。
            fresh.result = Some(Outcome::Failed);
            let message = l10n::text(
                langs,
                "upgrade-launch-updater-failed",
                &[("error", e.to_string().into())],
            );
            fresh.problem = Some(problem(Failure::UpdaterFailed, message));
            state::save(&layout.state_path(), &fresh, langs).map_err(UpgradeError::Storage)?;
        }
        Ok(())
    }

    fn remove_cancel_markers(&self) {
        let Ok(entries) = std::fs::read_dir(self.layout().upgrade_dir()) else {
            return;
        };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("cancel-")
                && let Err(e) = std::fs::remove_file(entry.path())
            {
                tracing::warn!(error = %e, "删除旧的取消标记失败");
            }
        }
    }

    /// 请求取消。结果以状态文件为准：`canceled`，或者已经往下走了。
    pub async fn cancel(&self, langs: &Languages) -> Result<CoreUpgradeStatus, UpgradeError> {
        let Some(last) = self.read_state(langs)?.filter(|s| !s.is_ended()) else {
            return Err(UpgradeError::TooLate(l10n::text(
                langs,
                "upgrade-not-upgrading",
                &[],
            )));
        };
        if last.phase != wonton_protocol::CoreUpgradePhase::Pulling {
            return Err(UpgradeError::TooLate(l10n::text(
                langs,
                "upgrade-cancel-too-late",
                &[],
            )));
        }
        let path = self.layout().cancel_path(&last.id);
        state::write_atomic(&path, b"", 0o600).map_err(UpgradeError::Storage)?;
        self.status(langs).await
    }
}
