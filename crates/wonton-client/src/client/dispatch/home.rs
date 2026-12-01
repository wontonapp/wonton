//! “家里”的连接、配对和服务器列表操作。

use wonton_protocol::HomeAction;

use super::super::*;

impl ClientCore {
    pub(super) fn home_action(&self, scope: &Scope, action: HomeAction) -> Result<(), CoreError> {
        match action {
            HomeAction::ConnectHome { ticket } => scope.home.connect(&ticket),
            HomeAction::PairHome { code, device_name } => {
                self.pair_home(code.expose(), &device_name)
            }
            HomeAction::DismissPairingFailure => scope.home.dismiss_pairing_failure(),
            HomeAction::CancelPairing => scope.home.cancel_pairing(),
            HomeAction::InviteDevice => {
                scope.home.invite()?;
                scope.chat.open_device_invite();
                Ok(())
            }
            HomeAction::CloseDeviceInvite => {
                scope.home.close_invite();
                scope.chat.close_device_invite();
                Ok(())
            }
            action @ (HomeAction::AddServer
            | HomeAction::CancelAddServer
            | HomeAction::SwitchServer { .. }
            | HomeAction::RenameServer { .. }
            | HomeAction::RemoveServer { .. }) => self.change_server(action),
            action @ (HomeAction::StartMatrixLogin { .. }
            | HomeAction::SubmitMatrixPassword { .. }
            | HomeAction::StartMatrixOidc { .. }
            | HomeAction::CompleteMatrixOidc { .. }
            | HomeAction::CancelMatrixLogin { .. }) => self.matrix_login.dispatch(action),
            HomeAction::RelaySettings { action } => scope.home.relay_settings(action),
            action @ (HomeAction::AppForegrounded
            | HomeAction::AppBackgrounded
            | HomeAction::NetworkChanged { .. }
            | HomeAction::RetryConnection) => self.lifecycle_action(scope, action),
        }
    }

    pub(super) fn change_server(&self, action: HomeAction) -> Result<(), CoreError> {
        match action {
            HomeAction::AddServer => self.change_servers(ServerList::add),
            HomeAction::CancelAddServer => self.change_servers(ServerList::cancel_add),
            HomeAction::SwitchServer { id } => self.change_servers(|servers| servers.switch(&id)),
            HomeAction::RenameServer { id, name } => {
                self.change_servers(|servers| servers.rename(&id, &name))
            }
            HomeAction::RemoveServer { id } => self.change_servers(|servers| servers.remove(&id)),
            _ => Err(CoreError::InvalidInput {
                reason: l10n!(CATALOG, language(), "servers-invalid-action"),
            }),
        }
    }
}
