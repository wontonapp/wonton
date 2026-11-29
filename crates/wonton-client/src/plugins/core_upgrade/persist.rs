use std::path::PathBuf;
use std::sync::Arc;

use super::super::{PluginsLink, lock};
use super::local::{Saved, UpgradeLocal};

const SAVED_FILE: &str = "core-upgrade.json";

impl PluginsLink {
    fn upgrade_file(&self) -> PathBuf {
        self.data_dir.join(SAVED_FILE)
    }

    /// App 启动：上次还盯着升级时接着盯，连上之前显示“暂时连不上”。
    pub(crate) fn restore_core_upgrade(self: &Arc<Self>) {
        let server = self.home.view().server_id;
        let saved = std::fs::read(self.upgrade_file())
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok())
            .filter(|saved| Some(&saved.server) == server.as_ref());
        let Some(saved) = saved else {
            return;
        };
        let watching = saved.watching.is_some();
        {
            let mut local = lock(&self.upgrade);
            local.skipped = saved.skipped;
            if let Some(watching) = saved.watching {
                local.status = Some(watching.status);
                local.deadline_ms = watching.deadline_ms;
                local.unreachable = true;
            }
        }
        self.publish_core_upgrade();
        if watching {
            self.follow_core_upgrade();
        }
    }

    pub(crate) fn forget_core_upgrade(&self) {
        {
            let mut local = lock(&self.upgrade);
            let epoch = local.epoch + 1;
            *local = UpgradeLocal {
                epoch,
                polling: local.polling,
                ..UpgradeLocal::default()
            };
        }
        if let Err(error) = std::fs::remove_file(self.upgrade_file())
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("could not remove the previous server's update record: {error}");
        }
    }

    /// 写不进去只影响 App 被杀后接不接得上，这次的显示不受影响。
    pub(super) fn save_core_upgrade(&self) {
        let Some(server) = self.home.view().server_id else {
            return;
        };
        let local = lock(&self.upgrade);
        let path = self.upgrade_file();
        let partial = path.with_extension("json.partial");
        let written = serde_json::to_vec(&local.saved(server))
            .map_err(std::io::Error::other)
            .and_then(|bytes| {
                std::fs::create_dir_all(&self.data_dir)?;
                std::fs::write(&partial, bytes)?;
                std::fs::rename(&partial, &path)
            });
        if let Err(error) = written {
            tracing::warn!("could not write the update record: {error}");
        }
    }
}
