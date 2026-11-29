//! 主房间的交接：装好后交给归属人，安装失败回滚时收回。

use super::super::manager::{InstallError, PluginManager};
use crate::matrix::ProvisionedBot;

impl PluginManager {
    /// 插件装好、健康检查通过后把主房间交给归属人（共享 Bot 是主人，`owner` 是它的用户名），返回这次是否
    /// 交出了；对方已经在里面（重装）时返回 false。早交出去的话，对方在 Bot 启动前发的话它收不到。
    pub(in crate::plugin) async fn hand_over_home_room(
        &self,
        owner: &str,
        bot: &ProvisionedBot,
    ) -> Result<bool, InstallError> {
        let langs = self.owner_languages();
        Ok(self.matrix()?.hand_over(owner, bot, &langs).await?)
    }

    /// 安装失败回滚：收回主房间，归属人退出、双方的 `m.direct` 都去掉，不留一条没有 Bot 应答的私聊。
    pub(in crate::plugin) async fn withdraw_home_room(
        &self,
        bot: &ProvisionedBot,
    ) -> Result<(), String> {
        let matrix = self.matrix().map_err(|e| e.to_string())?;
        let langs = self.owner_languages();
        matrix
            .withdraw(bot, &langs)
            .await
            .map_err(|e| e.to_string())
    }
}
