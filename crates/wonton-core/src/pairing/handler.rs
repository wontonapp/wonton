use std::time::Instant;

use iroh::EndpointId;
use wonton_tunnel::pair::{PairHandler, PairResponse, PairingSecret, RejectReason};

use crate::l10n;

use super::codes::prune;
use super::response::rejected;
use super::{CodeKind, Pairing};

/// 设备报的名字最多保留这么多个字符。
pub(super) const MAX_NAME_CHARS: usize = 64;

impl PairHandler for Pairing {
    fn pair(&self, device: EndpointId, secret: &PairingSecret, device_name: &str) -> PairResponse {
        let mut codes = self.lock();
        prune(&mut codes);
        let langs = (self.owner_languages)();
        let name: String = device_name.chars().take(MAX_NAME_CHARS).collect();
        let name = (!name.is_empty()).then_some(name);
        let Some(entry) = codes.get_mut(secret.expose()) else {
            // 内存表里没有：可能是归家人的码，存在家人记录里，核心重启后还在（ADR-0045）。
            return self.pair_with_member_code(
                device,
                secret.expose(),
                name.as_deref().unwrap_or(""),
                &langs,
            );
        };
        if let Some(used_by) = entry.used_by {
            // 同一台设备重发、而且它还在登记表里：第一次已经配上，回应可能只是没赶上（慢中继），幂等地再回一次。
            // 其他设备拿用过的码来、或者用过以后这台设备又被吊销了，都是 `used`。
            let registered = self.devices.contains(&device);
            tracing::debug!(%device, %used_by, registered, "pairing code already used");
            if used_by == device && registered {
                return PairResponse::Paired;
            }
            return rejected(
                RejectReason::Used,
                &l10n::text(&langs, "gateway-pair-code-used", &[]),
            );
        }
        if entry.expires_at <= Instant::now() {
            return rejected(
                RejectReason::Expired,
                &l10n::text(&langs, "gateway-pair-code-expired", &[]),
            );
        }
        let kind = entry.kind;
        let user = entry.user.clone();
        // 首次配对码只在登记表还是空的时候有效：判断和登记在登记表的同一把锁里，两台设备同时扫也只有一台配上。
        let added = self.devices.add_if(device, name, user, |devices| {
            kind == CodeKind::Invite || devices.is_empty() || devices.contains_key(&device)
        });
        match added {
            Ok(Some(_)) => {
                entry.used_by = Some(device);
                tracing::info!(device = %device.fmt_short(), ?kind, "设备扫码配对");
                PairResponse::Paired
            }
            Ok(None) => rejected(
                RejectReason::Closed,
                &l10n::text(&langs, "gateway-pair-first-used", &[]),
            ),
            Err(e) => {
                tracing::error!(error = %e, "配对时登记设备失败");
                rejected(
                    RejectReason::ServerError,
                    &l10n::text(
                        &langs,
                        "gateway-pair-register-failed",
                        &[("error", e.to_string().into())],
                    ),
                )
            }
        }
    }
}
