//! App 的前后台和网络变化。

use wonton_protocol::{DeviceNetwork, HomeAction};

use super::super::*;

impl ClientCore {
    pub(super) fn lifecycle_action(
        &self,
        scope: &Scope,
        action: HomeAction,
    ) -> Result<(), CoreError> {
        match action {
            HomeAction::AppForegrounded => {
                tracing::info!("the shell reports the app came to the foreground");
                self.app_lock.foregrounded();
                scope.foregrounded();
                Ok(())
            }
            HomeAction::AppBackgrounded => {
                tracing::info!("the shell reports the app went to the background");
                scope.backgrounded();
                self.app_lock.backgrounded(scope.handle());
                Ok(())
            }
            HomeAction::NetworkChanged { network } => {
                self.replay().network = Some(network);
                scope.home.network_changed(network);
                if network != DeviceNetwork::None {
                    scope.chat.foregrounded();
                }
                Ok(())
            }
            HomeAction::RetryConnection => scope.home.retry(),
            _ => Err(CoreError::InvalidInput {
                reason: l10n!(CATALOG, language(), "sessions-invalid-action"),
            }),
        }
    }
}
