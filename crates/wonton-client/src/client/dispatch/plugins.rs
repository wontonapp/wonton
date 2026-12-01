//! 插件操作：装、升、停、卸、出网代理、镜像和核心升级都交给插件作用域。

use wonton_protocol::PluginAction;

use super::super::*;

impl ClientCore {
    pub(super) fn plugin_action(
        &self,
        scope: &Scope,
        action: PluginAction,
    ) -> Result<(), CoreError> {
        match action {
            PluginAction::RefreshPlugins => {
                scope.plugins.refresh_installed();
                Ok(())
            }
            PluginAction::StartPlugin { plugin_id } => scope.plugins.start(plugin_id),
            PluginAction::StopPlugin { plugin_id } => scope.plugins.stop(plugin_id),
            PluginAction::SetPortMapping { plugin_id, enabled } => {
                scope.plugins.set_port_mapping(plugin_id, enabled)
            }
            PluginAction::RefreshStore { force } => {
                scope.plugins.refresh_store(force);
                Ok(())
            }
            PluginAction::InstallPlugin {
                preview,
                secrets,
                settings,
            } => scope.plugins.install(preview, secrets, settings),
            PluginAction::UpgradePlugin {
                preview,
                secrets,
                settings,
            } => scope.plugins.upgrade(preview, secrets, settings),
            PluginAction::RetryPluginInstall { id } => scope.plugins.retry_install(id),
            PluginAction::UninstallPlugin {
                id,
                delete_data,
                providers,
                dependents,
            } => scope
                .plugins
                .uninstall(id, delete_data, providers, dependents),
            PluginAction::SetPluginAudience { id, audience } => {
                scope.plugins.set_plugin_audience(id, audience)
            }
            PluginAction::DismissPluginTask { id } => scope.plugins.dismiss_task(&id),
            PluginAction::InstallNow { source } => scope.plugins.install_now(source),
            PluginAction::UpgradeNow { plugin_id } => scope.plugins.upgrade_now(plugin_id),
            PluginAction::UpgradeAll => scope.plugins.upgrade_all(),
            PluginAction::ReviewStoreUpdate { plugin_id } => {
                scope.plugins.review_store_update(&plugin_id)
            }
            PluginAction::DismissStoreUpdates => scope.plugins.dismiss_store_updates(),
            PluginAction::DismissStoreConfirmation => {
                scope.plugins.dismiss_confirmation();
                Ok(())
            }
            PluginAction::StartTakeover { id } => {
                scope.plugins.start_takeover(id);
                Ok(())
            }
            PluginAction::EndTakeover { id } => {
                scope.plugins.end_takeover(&id);
                Ok(())
            }
            PluginAction::RefreshEgressProxy => {
                scope.plugins.refresh_egress();
                Ok(())
            }
            PluginAction::SaveEgressProxy {
                address,
                direct_cidrs,
                use_plugin,
            } => scope
                .plugins
                .save_egress(&address, &direct_cidrs, use_plugin),
            PluginAction::ConfirmEgressProxy => scope.plugins.confirm_egress(),
            PluginAction::DismissEgressConfirmation => {
                scope.plugins.dismiss_egress_confirmation();
                Ok(())
            }
            PluginAction::RefreshRegistryMirror => {
                scope.plugins.refresh_registry_mirror();
                Ok(())
            }
            PluginAction::SaveRegistryMirror { mirror } => {
                scope.plugins.save_registry_mirror(mirror)
            }
            PluginAction::TestRegistryMirrors => scope.plugins.test_registry_mirrors(),
            action @ (PluginAction::RefreshCoreUpgrade { .. }
            | PluginAction::StartCoreUpgrade { .. }
            | PluginAction::CancelCoreUpgrade
            | PluginAction::SkipCoreUpgrade { .. }) => scope.plugins.dispatch_core_upgrade(action),
            PluginAction::SetPluginMediaPermission { plugin_id, allow } => {
                scope.plugins.set_media_permission(plugin_id, allow)
            }
            action @ (PluginAction::ListOwnerSecrets { .. }
            | PluginAction::ShowOwnerSecret { .. }
            | PluginAction::HideOwnerSecret { .. }
            | PluginAction::DismissOwnerSecrets { .. }) => {
                scope.plugins.dispatch_owner_secrets(action)
            }
        }
    }
}
