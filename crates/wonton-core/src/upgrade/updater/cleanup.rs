//! 升级成功后的清理：删旧备份和用不着的旧镜像。
use super::super::PROJECT;
use super::super::backup;
use super::Updater;

impl Updater<'_> {
    /// 只留这一次的备份、当前用的和回滚要用的镜像。删不掉不影响升级的结果。
    pub(super) async fn clean_up_after_completed(&self) {
        let dir = self.state.backup_dir.as_deref();
        if let Err(e) = backup::remove_others(&self.layout, dir) {
            tracing::warn!(error = %format!("{e:#}"), "清理旧备份失败");
        }
        let current = self.current_images().await;
        for image in &self.state.stale_images {
            if !current.contains(image)
                && !self.state.rollback_images.contains(image)
                && let Err(e) = self.host.remove_image(image).await
            {
                tracing::warn!(%image, error = %e, "删除旧镜像失败");
            }
        }
    }

    async fn current_images(&self) -> Vec<String> {
        match self.host.project_containers(PROJECT).await {
            Ok(containers) => containers.into_iter().map(|c| c.image).collect(),
            Err(e) => {
                tracing::warn!(error = %e, "查系统服务的容器失败");
                Vec::new()
            }
        }
    }
}
