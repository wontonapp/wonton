//! 停止放行时段。

use super::*;

impl CoreApi {
    /// 停止放行时段。核心回 404 说明已经结束了，主人要的就是这个。
    pub(crate) async fn stop_window(
        &self,
        card: &str,
        timeout: Duration,
    ) -> Result<(), PluginProblem> {
        let mut url = self.base.clone();
        url.set_path(&window_path(card));
        let (status, bytes) = self
            .exchange(Method::DELETE, url, None, "application/json", timeout)
            .await?;
        if status >= 400 && status != 404 {
            return Err(core_error(status, &bytes, None, None));
        }
        Ok(())
    }
}
