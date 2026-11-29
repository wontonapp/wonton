//! 建一个 Bot：代它登录设备、设置资料、准备主房间，存下记录。

use wonton_protocol::BotKeeper;

use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::{Manifest, PluginId};
use super::super::package::PluginPackage;
use super::store::BotEntry;
use super::text::{avatar, bot_localpart, display_name};
use crate::matrix::{BotSpec, MatrixError, ProvisionedBot};
use crate::secret::random_token;

impl PluginManager {
    /// 准备一个 Bot：代它登录一台新设备，设置资料，准备好主房间，把记录（含归属人和总线令牌）存下来。
    /// 已有记录时沿用账号、主房间和令牌，只换设备。建好后由调用方部署这个 Bot 的容器、把主房间交给
    /// 归属人（共享 Bot 是主人）。
    pub(in crate::plugin) async fn provision_bot(
        &self,
        id: &PluginId,
        manifest: &Manifest,
        bot: &str,
        keeper: BotKeeper,
        package: &PluginPackage,
    ) -> Result<ProvisionedBot, InstallError> {
        // 同时建的两个 Bot 不能分到同一个用户名，也不能同时改 Bot 记录。
        let _allocating = self.bot_allocation.lock().await;
        self.reserve_bot_web(manifest, bot)?;
        self.provision_bot_locked(id, manifest, bot, keeper, package)
            .await
    }

    /// 同 [`Self::provision_bot`]，调用方已持有 [`Self::bot_allocation`]。
    pub(in crate::plugin) async fn provision_bot_locked(
        &self,
        id: &PluginId,
        manifest: &Manifest,
        bot: &str,
        keeper: BotKeeper,
        package: &PluginPackage,
    ) -> Result<ProvisionedBot, InstallError> {
        let matrix = self.matrix()?;
        let store = self.store.bots();
        let mut plugin_bots = store.load(id)?;
        // 同一个 Bot 重试安装时沿用账号；其他 Bot 的令牌不变。
        let mut pending = store.pending(id)?;
        let existing = plugin_bots.bots.get(bot).cloned().or_else(|| {
            pending.get(bot).map(|intent| BotEntry {
                account: intent.account(),
                device_id: intent.device_id.clone(),
                keeper: intent.keeper.clone(),
                bus_token: intent.bus_token.clone(),
            })
        });
        if let Some(entry) = &existing {
            if entry.keeper != keeper {
                return Err(self.home_denied());
            }
            for device in matrix.devices(&entry.account.user_id).await? {
                matrix
                    .delete_device(&entry.account.user_id, &device)
                    .await?;
            }
        }
        let mut taken = store.localparts()?;
        self.reserve_friend_names(&mut taken);
        if let Some(members) = self.person_members.get() {
            taken.extend(members.list().into_iter().map(|member| member.username));
        }
        let langs = self.owner_languages();
        let spec = BotSpec {
            localpart: &bot_localpart(id, bot),
            taken: &taken,
            previous: existing.as_ref().map(|e| &e.account),
            device_name: &crate::l10n::text(
                &langs,
                "plugin-settings-bot-device-name",
                &[("id", id.as_str().into()), ("bot", bot.into())],
            ),
            display_name: &display_name(manifest),
            avatar: avatar(package, &langs)?,
            owner: &self.keeper_user(&keeper),
        };
        let reserved = matrix.reserve_bot_account(&spec).await?;
        let bus_token = existing
            .as_ref()
            .map_or_else(random_token, |entry| entry.bus_token.clone());
        pending.insert(
            bot.to_owned(),
            super::super::bot_intents::PendingBot {
                user_id: reserved.user_id.clone(),
                home_room: (!reserved.home_room.is_empty()).then(|| reserved.home_room.clone()),
                device_id: None,
                keeper: keeper.clone(),
                bus_token,
            },
        );
        store.save_pending(id, &pending)?;
        let spec = BotSpec {
            previous: Some(&reserved),
            ..spec
        };
        let provisioned = matrix
            .provision_bot_checkpointed(&spec, |provisioned| {
                let intent = pending.get_mut(bot).expect("reserved bot intent");
                intent.home_room = (!provisioned.account.home_room.is_empty())
                    .then(|| provisioned.account.home_room.clone());
                intent.device_id = Some(provisioned.device_id.clone());
                store
                    .save_pending(id, &pending)
                    .map_err(|error| MatrixError::Invalid(error.to_string()))
            })
            .await
            .map_err(|e| {
                if e.errcode() == "M_USER_DEACTIVATED" {
                    let user = existing.as_ref().map_or("", |e| e.account.user_id.as_str());
                    InstallError::Conflict(crate::l10n::text(
                        &langs,
                        "plugin-settings-bot-account-deactivated",
                        &[("user", user.into())],
                    ))
                } else {
                    e.into()
                }
            })?;
        let intent = pending.remove(bot).expect("checkpointed bot intent");
        if let Err(error) = store.publish_pending(id, bot, &provisioned, intent, &mut plugin_bots) {
            matrix
                .delete_device(&provisioned.account.user_id, &provisioned.device_id)
                .await?;
            return Err(error.into());
        }
        self.changed();
        self.initialize_default_avatars(package, bot, &provisioned)
            .await?;
        Ok(provisioned)
    }
}
