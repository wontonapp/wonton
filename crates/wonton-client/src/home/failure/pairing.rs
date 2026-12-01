//! 配对失败的状态：类别、说明，以及抹过敏感值的诊断。

use std::time::Duration;

use wonton_l10n::{Lang, l10n};
use wonton_protocol::{PairingFailure, PairingStatus};
use wonton_tunnel::TunnelError;
use wonton_tunnel::pair::PairingCode;

use super::message::{diagnostic, seconds, summary_key};
use super::redact::redact;
use crate::l10n::CATALOG;

pub(crate) fn pairing(
    code: &PairingCode,
    lang: Lang,
    elapsed: Duration,
    limit: Duration,
    error: &TunnelError,
    bind_failed: bool,
) -> PairingStatus {
    let reason = match error {
        TunnelError::Protocol { .. } | TunnelError::Unauthorized => PairingFailure::Protocol,
        _ => PairingFailure::TransportUnavailable,
    };
    let relays = code
        .relays
        .iter()
        .map(|relay| {
            relay
                .url
                .as_str()
                .split(['?', '#'])
                .next()
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(", ");
    PairingStatus::Failed {
        reason,
        message: pairing_message(pairing_reason_key(error, bind_failed), elapsed, limit, lang),
        diagnostic: Some(redact(
            code,
            &l10n!(
                CATALOG,
                lang,
                "home-pairing-diagnostic",
                addresses = format!("{:?}", code.direct_addrs),
                relays = relays,
                error = diagnostic(error, lang)
            ),
        )),
    }
}

pub(crate) fn pairing_reason_key(error: &TunnelError, bind_failed: bool) -> &'static str {
    if bind_failed {
        "home-pairing-network-setup-failed"
    } else {
        summary_key(error)
    }
}

pub(crate) fn pairing_message(
    reason: &'static str,
    elapsed: Duration,
    limit: Duration,
    lang: Lang,
) -> String {
    l10n!(
        CATALOG,
        lang,
        "home-pairing-failed-detail",
        reason = l10n!(CATALOG, lang, reason),
        elapsed_seconds = seconds(elapsed),
        stage_seconds = seconds(limit)
    )
}
