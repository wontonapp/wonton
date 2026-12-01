//! 回滚的收尾：撤网络、删目录和密钥、清安装记录。

use super::Undo;
use super::rollback::note_for;
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manager::PluginManager;

impl PluginManager {
    pub(super) async fn rollback_networks(
        &self,
        undo: &Undo,
        langs: &Languages,
        failures: &mut Vec<String>,
    ) {
        let mut note = note_for(langs, failures);
        if let Some(network) = &undo.lan_network {
            let result = self.engine.remove_network(network).await;
            note(
                l10n::text(
                    langs,
                    "plugin-install-rb-network",
                    &[("network", network.as_str().into())],
                ),
                result.map_err(|e| e.to_string()),
            );
        }
        if let Some(network) = &undo.network {
            if let (true, Some(core)) = (undo.core_attached, &self.cfg.core_container) {
                let result = self.engine.disconnect_network(network, core).await;
                note(
                    l10n::text(
                        langs,
                        "plugin-install-rb-core-leave-network",
                        &[("network", network.as_str().into())],
                    ),
                    result.map_err(|e| e.to_string()),
                );
            }
            let result = self.detach_relay(network).await;
            note(
                l10n::text(
                    langs,
                    "plugin-install-rb-egress-leave-network",
                    &[("network", network.as_str().into())],
                ),
                result.map_err(|e| e.to_string()),
            );
            let result = self.detach_mailpit(network).await;
            note(
                format!("Mailpit 离开网络 {network}"),
                result.map_err(|e| e.to_string()),
            );
            note(
                l10n::text(
                    langs,
                    "plugin-install-rb-network",
                    &[("network", network.as_str().into())],
                ),
                self.engine
                    .remove_network(network)
                    .await
                    .map_err(|e| e.to_string()),
            );
        }
    }

    pub(super) async fn rollback_files(
        &self,
        undo: &Undo,
        langs: &Languages,
        failures: &mut Vec<String>,
    ) {
        let mut note = note_for(langs, failures);
        if let Some(dir) = &undo.app_dir_created {
            note(
                l10n::text(
                    langs,
                    "plugin-install-rb-directory",
                    &[("dir", dir.display().to_string().into())],
                ),
                std::fs::remove_dir_all(dir).map_err(|e| e.to_string()),
            );
        }
        if let Some((id, before)) = &undo.secrets_before {
            let store = self.store.secrets();
            let restored = match before {
                Some(secrets) => store.save(id, secrets),
                None => store.remove(id),
            };
            note(
                l10n::text(
                    langs,
                    "plugin-install-rb-secret",
                    &[("id", id.to_string().into())],
                ),
                restored.map_err(|e| e.to_string()),
            );
        }
    }

    pub(super) fn rollback_install_record(&self, undo: &Undo, failures: &mut Vec<String>) {
        for (capability, id) in &undo.hosted {
            if let Err(error) = self.hosted_dirs().remove(capability, id) {
                failures.push(format!("{capability}/{id}: {error}"));
            }
        }
        if let Some(id) = &undo.record
            && let Err(error) = self.store.remove(id)
        {
            failures.push(error.to_string());
        }
    }
}
