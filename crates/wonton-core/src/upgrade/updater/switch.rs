//! 换镜像：改 `.env` 里的镜像版本，在新镜像里跑 `init`。
use wonton_protocol::{CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase};

use super::super::envfile::EnvFile;
use super::super::host::Mount;
use super::Updater;
use super::fail::{Halt, halt};

impl Updater<'_> {
    pub(super) async fn switching(&mut self) -> Result<(), Halt> {
        self.window_left()?;
        self.switch_image().await?;
        self.enter(Phase::Starting)?;
        Ok(())
    }

    /// 改 `.env`，在新镜像里执行 `init`。重做也不怕：`init` 不动已有的密钥。
    pub(super) async fn switch_image(&self) -> Result<(), Halt> {
        let path = self.layout.env_path();
        let env = EnvFile::read(&path).map_err(|e| halt(Failure::Upstream, format!("{e:#}")))?;
        if let Some(key) = env.missing_required_key() {
            return Err(halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-env-missing-key",
                    &[
                        ("path", path.display().to_string().into()),
                        ("key", key.into()),
                    ],
                ),
            ));
        }
        let domain = env.get("WONTON_BASE_DOMAIN").unwrap_or_default().to_owned();
        let target = self.state.to.image.clone();
        env.write_image(&path, &target)?;
        let install = self.layout.install_dir.display().to_string();
        let mounts = vec![
            Mount::same_path(&self.layout.install_dir, false),
            Mount::same_path(&self.layout.data_dir, true),
        ];
        let output = self
            .run_once(
                "wonton-updater-init",
                &target,
                &["init", &install, &domain],
                mounts,
            )
            .await?;
        if output.exit_code != 0 {
            // 跳不过去的版本在这里拒绝，并写明先升到哪个版本（已定 3）。
            let message = self.msg(
                "upgrade-init-failed",
                &[("error", output.stderr.trim().into())],
            );
            return Err(halt(Failure::InitFailed, message));
        }
        Ok(())
    }
}
