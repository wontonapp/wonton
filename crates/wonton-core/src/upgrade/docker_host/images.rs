//! 拉取镜像，按层回报进度。

use std::collections::HashMap;

use futures_util::StreamExt;

use super::super::host::{Progress, Result};
use super::super::state::PULL_STALL;
use super::DockerHost;
use super::errors::{bollard_message, failed};
use crate::l10n;

impl DockerHost {
    pub(super) async fn pull_image(
        &self,
        image: &str,
        progress: &(dyn Fn(Progress) + Send + Sync),
    ) -> Result<()> {
        let options = bollard::query_parameters::CreateImageOptionsBuilder::default()
            .from_image(image)
            .build();
        let mut stream = self.engine.docker.create_image(Some(options), None, None);
        let mut layers: HashMap<String, (u64, u64)> = HashMap::new();
        loop {
            let item = tokio::time::timeout(PULL_STALL, stream.next())
                .await
                .map_err(|_| {
                    failed(l10n::text(
                        &self.langs(),
                        "upgrade-pull-stalled",
                        &[("image", image.into())],
                    ))
                })?;
            let Some(item) = item else {
                return Ok(());
            };
            let item = item.map_err(|e| failed(bollard_message(e)))?;
            if let (Some(id), Some(detail)) = (item.id, item.progress_detail) {
                let (current, total) = (detail.current.unwrap_or(0), detail.total.unwrap_or(0));
                if total > 0 {
                    layers.insert(id, (current.max(0) as u64, total as u64));
                    progress(Progress {
                        done: layers.values().map(|(c, _)| c).sum(),
                        total: layers.values().map(|(_, t)| t).sum(),
                    });
                }
            }
        }
    }
}
