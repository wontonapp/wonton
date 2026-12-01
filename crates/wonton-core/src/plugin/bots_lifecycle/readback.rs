//! 从还在运行的旧容器读回 Matrix 令牌，拼出每个 Bot 的运行变量。

use std::collections::BTreeMap;

use super::super::bot_services::{BotVars, DEFAULT_BOT};
use super::super::bots::{BotEntry, is_bot};
use super::super::egress;
use super::super::manager::{InstallError, PluginManager};
use super::super::models;
use super::super::package::PluginPackage;
use super::super::render::{Deployment, InstallContext, render};
use crate::config::PLUGIN_MCP_HOST;
use crate::plugin::languages::Languages;

/// 一个 Bot 的总线地址：令牌在路径里，Agent 的配置不用改（每个 MCP 客户端都支持 URL）。
fn mcp_url(port: u16, token: &str) -> String {
    format!("http://{PLUGIN_MCP_HOST}:{port}/mcp/{token}")
}

impl PluginManager {
    /// 所有 Bot 的运行变量，Matrix 令牌从还在运行的旧容器读回（升级、按代理重建、名单变了重建都用）。
    /// 没有声明 `bots` 的插件只有一个 Bot，它的身份由调用方放进插件级变量。
    pub(in crate::plugin) async fn bot_runtimes_read_back(
        &self,
        package: &PluginPackage,
        base: &InstallContext,
        langs: &Languages,
    ) -> Result<BTreeMap<String, BotVars>, InstallError> {
        let manifest = &package.manifest;
        if !is_bot(manifest) {
            return Ok(BTreeMap::new());
        }
        let id = &manifest.id;
        let records = self.store.bots().load(id)?;
        if records.bots.is_empty() {
            return Err(egress::cannot_read(
                langs,
                crate::l10n::text(langs, "plugin-settings-egress-bot-record-missing", &[]),
            ));
        }
        let mut bots = BTreeMap::new();
        for (bot, entry) in &records.bots {
            let runtime = self
                .bot_runtime_read_back(package, base, bot, entry, langs)
                .await?;
            bots.insert(bot.clone(), runtime);
        }
        Ok(bots)
    }

    pub(in crate::plugin) async fn bot_runtime_read_back(
        &self,
        package: &PluginPackage,
        base: &InstallContext,
        bot: &str,
        entry: &BotEntry,
        langs: &Languages,
    ) -> Result<BotVars, InstallError> {
        self.prepare_bot_dependencies(&package.manifest, bot, langs, None)
            .await?;
        let mut runtime = self.stored_bot_runtime(package, bot, entry)?;
        let single = package.manifest.bots.is_none();
        // 用占位令牌渲染，定位引用令牌的服务，再从旧容器读回真值。
        let mut probing = base.clone();
        probing.bots.clear();
        if single {
            probing.matrix = runtime.matrix.clone();
            probing.mcp_url = runtime.mcp_url.clone();
            probing.capabilities.extend(runtime.dependencies.clone());
        }
        probing.bots.insert(bot.to_owned(), runtime.clone());
        let plan = render(package, &probing, langs)?;
        if let (Some(token), Some(matrix)) = (
            self.read_bot_token(&plan, bot, single, langs).await?,
            runtime.matrix.as_mut(),
        ) {
            matrix.access_token = token;
        }
        Ok(runtime)
    }

    /// 从还在运行的旧容器里读回一个 Bot 的 Matrix 令牌：容器按计划里的 Bot 标签对应；旧容器按没有
    /// `--<Bot>` 后缀的名字再找一次（新版本才开始声明 `bots` 的插件）。没有服务引用令牌时不用读。
    pub(in crate::plugin) async fn read_bot_token(
        &self,
        plan: &Deployment,
        bot: &str,
        single: bool,
        langs: &Languages,
    ) -> Result<Option<String>, InstallError> {
        let owners: std::collections::HashMap<&str, Option<&str>> = plan
            .containers
            .iter()
            .map(|c| (c.name.as_str(), c.bot.as_deref()))
            .collect();
        let mut token: Option<String> = None;
        for use_ in
            egress::token_uses(plan, langs).map_err(|reason| egress::cannot_read(langs, reason))?
        {
            let owner = owners.get(use_.container.as_str()).copied().flatten();
            if !single && owner != Some(bot) {
                continue;
            }
            let mut name = use_.container.clone();
            let mut info = self.engine.inspect_container(&name).await?;
            let default_suffix = format!("--{bot}");
            if info.is_none() && (single || bot == DEFAULT_BOT) && name.ends_with(&default_suffix) {
                name.truncate(name.len() - default_suffix.len());
                info = self.engine.inspect_container(&name).await?;
            }
            let info = info.ok_or_else(|| {
                egress::cannot_read(
                    langs,
                    crate::l10n::text(
                        langs,
                        "plugin-settings-egress-old-container-gone",
                        &[("container", name.as_str().into())],
                    ),
                )
            })?;
            let env = info.config.and_then(|c| c.env).unwrap_or_default();
            let found = use_.read(&env).ok_or_else(|| {
                egress::cannot_read(
                    langs,
                    crate::l10n::text(
                        langs,
                        "plugin-settings-egress-token-not-in-env",
                        &[
                            ("container", name.as_str().into()),
                            ("variable", use_.variable.as_str().into()),
                        ],
                    ),
                )
            })?;
            if token.as_ref().is_some_and(|t| *t != found) {
                return Err(egress::cannot_read(
                    langs,
                    crate::l10n::text(langs, "plugin-settings-egress-token-mismatch", &[]),
                ));
            }
            token = Some(found);
        }
        Ok(token)
    }

    /// 存下来的一个 Bot 的变量：Matrix 身份的令牌是占位值（读回后替换），模型凭据和总线地址照记录。
    pub(in crate::plugin) fn stored_bot_runtime(
        &self,
        package: &PluginPackage,
        bot: &str,
        entry: &BotEntry,
    ) -> Result<BotVars, InstallError> {
        let manifest = &package.manifest;
        let model_key = (models::uses_models(manifest) && manifest.bots.is_some())
            .then(|| {
                let name = format!("{}/{bot}", manifest.id);
                self.store.model_keys().stored_key(&manifest.id, &name)
            })
            .flatten();
        let (ai_level, keeper_read_only) = self.bot_levels(&entry.keeper);
        Ok(BotVars {
            model_key,
            matrix: Some(self.stored_matrix_vars(entry)?),
            mcp_url: Some(mcp_url(self.cfg.gateway_port, &entry.bus_token)),
            app_url: None,
            oidc: None,
            dependencies: self.dependency_vars(manifest, Some(bot))?,
            ai_level,
            keeper_read_only,
        })
    }
}
