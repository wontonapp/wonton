//! 取密钥失败的原因归到密钥页自己的类别。

use wonton_protocol::{OwnerSecretFailure, OwnerSecretProblem, PluginFailure, PluginProblem};

use super::super::api::CoreApiError;

pub(super) fn connection_problem(error: PluginProblem) -> OwnerSecretProblem {
    OwnerSecretProblem {
        reason: match error.reason {
            PluginFailure::TransportUnavailable => OwnerSecretFailure::TransportUnavailable,
            PluginFailure::Unauthorized => OwnerSecretFailure::Unauthenticated,
            _ => OwnerSecretFailure::Protocol,
        },
        message: error.message,
    }
}

pub(super) fn problem(error: CoreApiError) -> OwnerSecretProblem {
    match error {
        CoreApiError::Transport(error) => connection_problem(error),
        CoreApiError::Protocol(message) => OwnerSecretProblem {
            reason: OwnerSecretFailure::Protocol,
            message,
        },
        CoreApiError::Http {
            status,
            kind,
            message,
            ..
        } => {
            let reason = match kind.as_deref() {
                Some("unauthenticated") => OwnerSecretFailure::Unauthenticated,
                Some("cross_site") => OwnerSecretFailure::CrossSite,
                Some("permission_required") => OwnerSecretFailure::PermissionRequired,
                Some("not_installed") => OwnerSecretFailure::NotInstalled,
                Some("not_found") => OwnerSecretFailure::NotFound,
                Some("not_ready") => OwnerSecretFailure::NotReady,
                Some(_) if status >= 500 => OwnerSecretFailure::Upstream,
                Some(_) => OwnerSecretFailure::Other,
                None if status == 401 => OwnerSecretFailure::Unauthenticated,
                None if status == 403 || status == 502 => OwnerSecretFailure::TransportUnavailable,
                None if status >= 500 => OwnerSecretFailure::Upstream,
                None => OwnerSecretFailure::Protocol,
            };
            OwnerSecretProblem { reason, message }
        }
    }
}
