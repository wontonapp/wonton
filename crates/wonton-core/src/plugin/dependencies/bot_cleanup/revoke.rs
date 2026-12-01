//! 撤销被断开连接在提供方那边的凭据；撤销失败时把原因写回连接。

use super::super::{Connection, InstallError, Languages, PluginManager, Provider, service};

impl PluginManager {
    pub(super) async fn revoke_capability_bot_connection(
        &self,
        c: &Connection,
        providers: &[Provider],
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let Some(provider) = providers.iter().find(|p| p.id.as_str() == c.provider) else {
            return Ok(());
        };
        let Some(commands) = service(&provider.listed.manifest, &c.capability)
            .and_then(|spec| spec.credentials.as_ref())
        else {
            return Ok(());
        };
        if let Err(error) = self
            .capability_command(
                provider,
                &c.capability,
                commands,
                false,
                &c.credential_name(),
                None,
                langs,
            )
            .await
        {
            self.dependencies.change(|state| {
                if let Some(stored) = state
                    .connections
                    .iter_mut()
                    .find(|stored| stored.same_pair(c))
                {
                    stored.problem = Some(error.to_string());
                }
            })?;
            return Err(error);
        }
        Ok(())
    }
}
