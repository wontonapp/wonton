use std::sync::Arc;

use wonton_protocol::{ClientsAction, CoreError};

use super::ClientsDomainLink;

impl ClientsDomainLink {
    pub(crate) fn dispatch(self: &Arc<Self>, action: ClientsAction) -> Result<(), CoreError> {
        match action {
            ClientsAction::RefreshDomain => {
                self.refresh();
                Ok(())
            }
            ClientsAction::CancelDomain => {
                self.cancel();
                Ok(())
            }
            ClientsAction::SelectDomainProvider { code } => {
                self.select(code);
                Ok(())
            }
            ClientsAction::SaveDomain {
                suffix,
                provider,
                credentials,
                other_credentials,
                accept_terms,
            } => self.save(
                suffix,
                provider,
                credentials,
                other_credentials,
                accept_terms,
            ),
            ClientsAction::RetryCertificate => {
                self.retry();
                Ok(())
            }
            ClientsAction::DismissDomainProblem => {
                self.view.send_modify(|view| view.problem = None);
                Ok(())
            }
            _ => Err(CoreError::NotReady {
                reason: "clients module is not wired yet".into(),
            }),
        }
    }
}
