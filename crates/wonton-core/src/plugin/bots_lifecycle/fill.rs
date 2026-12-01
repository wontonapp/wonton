//! 把 Bot 的运行变量填进安装上下文（渲染前）。

use super::super::bot_services::DEFAULT_BOT;
use super::super::bots::is_bot;
use super::super::egress;
use super::super::manager::{InstallError, PluginManager};
use super::super::package::PluginPackage;
use super::super::render::InstallContext;
use crate::plugin::languages::Languages;

impl PluginManager {
    /// Bot 插件的 Matrix 变量和总线地址：令牌从还在运行的旧容器读回（容器还没动），按 Bot 填进上下文。
    pub(in crate::plugin) async fn fill_bot_vars(
        &self,
        package: &PluginPackage,
        ctx: &mut InstallContext,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let manifest = &package.manifest;
        if !is_bot(manifest) {
            return Ok(());
        }
        let runtimes = self.bot_runtimes_read_back(package, ctx, langs).await?;
        if manifest.bots.is_some() {
            ctx.bots = runtimes;
        } else if let Some(runtime) = runtimes.get(DEFAULT_BOT) {
            // 单个 Bot 的插件：身份在插件级变量里。旧版本没有服务引用令牌时读不回来，报错不让容器
            // 拿着空令牌起来。
            let matrix = runtime.matrix.clone().ok_or_else(|| {
                egress::cannot_read(
                    langs,
                    crate::l10n::text(langs, "plugin-settings-egress-token-not-used", &[]),
                )
            })?;
            if matrix.access_token.is_empty() {
                return Err(egress::cannot_read(
                    langs,
                    crate::l10n::text(langs, "plugin-settings-egress-token-not-used", &[]),
                ));
            }
            // 默认头像只补不覆盖（ADR-0044）：升级换包后补上没设置过的。
            self.fill_default_avatars(package, DEFAULT_BOT, &matrix.user_id)
                .await?;
            ctx.matrix = Some(matrix);
            ctx.mcp_url = runtime.mcp_url.clone();
            ctx.capabilities.extend(runtime.dependencies.clone());
        }
        self.fill_bot_web_vars(manifest, ctx)?;
        Ok(())
    }
}
