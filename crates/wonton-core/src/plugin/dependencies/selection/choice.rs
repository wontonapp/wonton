//! 使用方给自己选一个提供方，覆盖默认。

use wonton_protocol::ConsumerCapabilityChoice;

use super::super::{InstallError, Languages, PluginId, PluginManager};

impl PluginManager {
    pub async fn set_consumer_capability(
        &self,
        consumer: &PluginId,
        choice: ConsumerCapabilityChoice,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        self.set_capability_binding(consumer, None, choice, None, langs)
            .await
    }
}
