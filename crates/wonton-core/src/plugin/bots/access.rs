//! 哪些插件要 Bot、Bot 归谁用、按归属人给什么 AI 级别，和注入给它的 Matrix 访问变量。

use wonton_protocol::{AiLevel, BotKeeper};

use super::super::bot_services;
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::{Manifest, Permission};
use super::super::vars::MatrixVars;
use super::store::BotEntry;
use crate::config::PLUGIN_MATRIX_HOST;
use crate::matrix::ProvisionedBot;

pub(in crate::plugin) fn is_bot(manifest: &Manifest) -> bool {
    manifest.permissions.contains(&Permission::MatrixBot)
}

impl PluginManager {
    /// 归属人里主房间交给谁、注入的名单算谁：私人 Bot 是归属人，共享 Bot 是主人（家人加入后名单再变长）。
    pub(in crate::plugin) fn keeper_user(&self, keeper: &BotKeeper) -> String {
        match keeper {
            BotKeeper::User { username } => username.clone(),
            BotKeeper::Household | BotKeeper::Other => self.cfg.owner.clone(),
        }
    }

    /// Bot 容器按归属人注入的 AI 级别（ADR-0088 第 5、8 节）：私人 Bot 按归属人的角色，共享 Bot 按
    /// 能用人里最低的；解析不出按只读并记日志，和总线的封顶同用 [`crate::ai_level`]。归属人是只读
    /// 级别的私人 Bot，共享文件夹挂载一律只读；共享 Bot 没有归属人，不按人算。
    pub(in crate::plugin) fn bot_levels(&self, keeper: &BotKeeper) -> (AiLevel, bool) {
        let roles = self
            .person_roles
            .read()
            .expect("person roles lock poisoned");
        let records = self
            .person_members
            .get()
            .map(|members| (members.as_ref(), roles.as_ref()));
        match keeper {
            BotKeeper::User { username } => {
                let level = crate::ai_level::person_ai(&self.cfg.owner, records, username);
                (level, level == AiLevel::ReadOnly)
            }
            BotKeeper::Household => (crate::ai_level::shared_bot_ai(records), false),
            BotKeeper::Other => {
                tracing::warn!("Bot 没有归属人记录，AI 动手按只读注入");
                (AiLevel::ReadOnly, false)
            }
        }
    }

    /// 注入给一个 Bot 的服务的 `WONTON_MATRIX_*`：经核心在插件网络里的别名访问 Matrix 客户端接口，
    /// `WONTON_MATRIX_ALLOWED_USERS` 是它听的人：归属人和已成立的联系人。
    pub(in crate::plugin) fn matrix_vars(&self, bot: &ProvisionedBot) -> MatrixVars {
        MatrixVars {
            homeserver: format!("http://{PLUGIN_MATRIX_HOST}:{}", self.cfg.gateway_port),
            user_id: bot.account.user_id.clone(),
            access_token: bot.access_token.clone(),
            allowed_users: self.allowed_users(bot.owner.clone(), &bot.account.user_id),
            home_room: bot.account.home_room.clone(),
        }
    }

    /// 把默认 Bot 的身份填进安装上下文：单个 Bot 的插件放插件级变量，声明了 `bots` 的再放按 Bot 的
    /// 变量（安装和升级新建 Bot 后都用它）。
    pub(in crate::plugin) fn fill_default_bot_vars(
        &self,
        manifest: &Manifest,
        bot: &ProvisionedBot,
        ctx: &mut super::super::render::InstallContext,
    ) -> Result<(), InstallError> {
        ctx.matrix = Some(self.matrix_vars(bot));
        let dependencies = self.dependency_vars(manifest, Some(bot_services::DEFAULT_BOT))?;
        if manifest.bots.is_none() {
            ctx.capabilities.extend(dependencies.clone());
        }
        // Bot 的变量先放齐（模型凭据、Matrix 身份），总线地址只有申请了 tools 的插件才有。
        if manifest.bots.is_some() {
            // 默认 Bot 归主人（安装时按主人代登录），级别走归属人的解析。
            let (ai_level, keeper_read_only) = self.bot_levels(&BotKeeper::User {
                username: self.cfg.owner.clone(),
            });
            ctx.bots.insert(
                bot_services::DEFAULT_BOT.to_owned(),
                bot_services::BotVars {
                    model_key: ctx
                        .models
                        .as_ref()
                        .and_then(|m| m.bot_keys.get(bot_services::DEFAULT_BOT).cloned()),
                    matrix: ctx.matrix.clone(),
                    mcp_url: None,
                    dependencies,
                    ai_level,
                    keeper_read_only,
                    ..Default::default()
                },
            );
        }
        if !manifest.permissions.contains(&Permission::Tools) {
            return Ok(());
        }
        let plugin_bots = self.store.bots().load(&manifest.id)?;
        let entry = plugin_bots
            .bots
            .get(bot_services::DEFAULT_BOT)
            .ok_or_else(|| InstallError::Storage("Missing default Bot record".to_owned()))?;
        let url = format!(
            "http://{}:{}/mcp/{}",
            crate::config::PLUGIN_MCP_HOST,
            self.cfg.gateway_port,
            entry.bus_token
        );
        ctx.mcp_url = Some(url.clone());
        if let Some(vars) = ctx.bots.get_mut(bot_services::DEFAULT_BOT) {
            vars.mcp_url = Some(url);
        }
        Ok(())
    }

    /// 存下来的一个 Bot 的 Matrix 变量：令牌是占位值（重建时从旧容器读回），名单按归属人算
    /// （私人 Bot 是归属人，共享 Bot 是主人）。
    pub(in crate::plugin) fn stored_matrix_vars(
        &self,
        entry: &BotEntry,
    ) -> Result<MatrixVars, InstallError> {
        let matrix = self.matrix()?;
        let owner = self.keeper_user(&entry.keeper);
        Ok(MatrixVars {
            homeserver: format!("http://{PLUGIN_MATRIX_HOST}:{}", self.cfg.gateway_port),
            user_id: entry.account.user_id.clone(),
            access_token: super::super::egress::PLACEHOLDER.to_owned(),
            allowed_users: self.allowed_users(matrix.user_id(&owner), &entry.account.user_id),
            home_room: entry.account.home_room.clone(),
        })
    }
}
