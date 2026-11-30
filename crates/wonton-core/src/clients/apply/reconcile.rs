//! 对账和启动时按记录重放开关模型，不依赖还没恢复的内存插件表。

use super::model::apply_model;
use crate::entry_settings::EntrySettings;
use crate::gateway::Gateway;

/// 对账和启动共用开关模型；不得依赖尚未恢复的内存插件表。
pub(crate) async fn reconcile(gateway: &Gateway) -> Result<(), String> {
    let Some(entry) = &gateway.entry else {
        return Ok(());
    };
    let _serial = gateway.clients_apply.lock().await;
    let _record = gateway.plugins.clients_record_lock().await;
    if EntrySettings::load(entry.install_dir())
        .map_err(|error| error.to_string())?
        .is_none()
    {
        return entry
            .reconcile(None)
            .await
            .map_err(|error| error.to_string());
    }
    apply_model(gateway, None)
        .await
        .map_err(|error| error.localized_message(&crate::plugin::languages::Languages::default()))
}
