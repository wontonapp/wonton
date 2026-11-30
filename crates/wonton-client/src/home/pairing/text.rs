use std::time::Duration;

use wonton_l10n::{Lang, l10n};
use wonton_protocol::{JoinOutcome, JoinRoleView, PairingFailure, PairingStatus, RoleDef};
use wonton_tunnel::pair::RejectReason;

use crate::l10n::CATALOG;

pub(super) enum PairingText {
    UnsupportedVersion,
    Rejected(RejectReason),
    Transport {
        reason: &'static str,
        elapsed: Duration,
        limit: Duration,
    },
    Timeout(Duration),
    Aborted,
    Setup,
}

impl PairingText {
    pub(super) fn render(&self, lang: Lang) -> String {
        match self {
            Self::UnsupportedVersion => l10n!(CATALOG, lang, "home-code-unsupported-version"),
            Self::Rejected(reason) => super::super::pairing_code::rejection(*reason, lang),
            Self::Transport {
                reason,
                elapsed,
                limit,
            } => super::super::failure::pairing_message(reason, *elapsed, *limit, lang),
            Self::Timeout(deadline) => l10n!(
                CATALOG,
                lang,
                "home-pairing-timeout",
                seconds = super::super::failure::seconds(*deadline)
            ),
            Self::Aborted => l10n!(CATALOG, lang, "home-pairing-aborted"),
            Self::Setup => l10n!(CATALOG, lang, "home-pairing-setup-failed"),
        }
    }
}

pub(super) fn failed(reason: PairingFailure, message: String) -> PairingStatus {
    PairingStatus::Failed {
        reason,
        message,
        diagnostic: None,
    }
}

pub(super) fn joining(
    outcome: JoinOutcome,
    role: Option<&RoleDef>,
    invited_by: Option<String>,
) -> PairingStatus {
    match outcome {
        // 不认识的加入结果按“等批”算：比报失败让被邀请的人重扫码稳。
        JoinOutcome::Pending | JoinOutcome::Other => PairingStatus::JoinPending {
            role: role.map(join_role),
            invited_by,
        },
        JoinOutcome::Rejected => failed(PairingFailure::JoinRejected, String::new()),
        JoinOutcome::CodeUsed => failed(PairingFailure::CodeUsed, String::new()),
        JoinOutcome::Approved => unreachable!("approved is handled above"),
    }
}

/// 加入页上给被邀请的人看的角色：名字、模板和这个角色放行的权限项。
pub(super) fn join_role(role: &RoleDef) -> JoinRoleView {
    JoinRoleView {
        role_id: role.id.clone(),
        name: (!role.name.trim().is_empty()).then(|| role.name.trim().to_owned()),
        template: role.template,
        abilities: role.permissions.abilities(),
    }
}

pub(super) fn rejected(reason: RejectReason) -> PairingFailure {
    match reason {
        RejectReason::Expired => PairingFailure::Expired,
        RejectReason::Used => PairingFailure::Used,
        RejectReason::Closed => PairingFailure::Closed,
        RejectReason::BadRequest => PairingFailure::Protocol,
        RejectReason::ServerError => PairingFailure::Upstream,
        RejectReason::UnknownCode | RejectReason::Other => PairingFailure::Rejected,
    }
}
