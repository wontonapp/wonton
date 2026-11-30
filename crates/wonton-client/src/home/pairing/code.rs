use serde_json::json;
use wonton_l10n::l10n;
use wonton_protocol::{CoreError, PairingFailure, PairingStatus};
use wonton_tunnel::pair::{InvalidCode, PairingCode};

use super::super::HomeLink;
use super::super::ticket::Ticket;
use super::text::PairingText;
use crate::l10n::{CATALOG, language};

impl HomeLink {
    /// Validate before changing server scope so an invalid scan does not leave the active server.
    pub(crate) fn validate_pairing(
        &self,
        text: &str,
        device_name: &str,
    ) -> Result<Option<PairingCode>, CoreError> {
        let code = match PairingCode::parse(text) {
            Ok(code) => code,
            Err(error @ InvalidCode::UnsupportedVersion(_)) => {
                let diagnostic = super::super::pairing_code::diagnostic(&error);
                tracing::info!(%diagnostic, "pairing code rejected");
                self.set_pairing(
                    PairingStatus::Failed {
                        reason: PairingFailure::Protocol,
                        message: String::new(),
                        diagnostic: Some(diagnostic),
                    },
                    PairingText::UnsupportedVersion,
                );
                return Ok(None);
            }
            Err(error) => {
                let diagnostic = super::super::pairing_code::diagnostic(&error);
                tracing::info!(%diagnostic, "pairing code rejected");
                return Err(CoreError::InvalidInput {
                    reason: super::super::pairing_code::summary(&error, language()),
                });
            }
        };
        // 名字是设备在主人设备列表里的标识，空名字配上去以后没法认。App 的配对页默认带设备名，只有清空了才会走到这里。
        let device_name = device_name.trim();
        if device_name.is_empty() {
            return Err(CoreError::InvalidInput {
                reason: l10n!(CATALOG, language(), "home-pairing-name-empty"),
            });
        }
        // 码里的地址和域名还要能变成一份合法的连接信息：配上以后存不下，码已经用掉了，只能重新发码再扫一遍。
        // 先在这里拒，配对页当场报出是哪一项不对。
        if Ticket::parse(&ticket(&code, device_name)).is_err() {
            tracing::info!("pairing code cannot produce usable connection information");
            return Err(CoreError::InvalidInput {
                reason: l10n!(CATALOG, language(), "home-code-invalid"),
            });
        }
        Ok(Some(code))
    }
}

/// 存下来的连接信息：码里的服务端地址、基础域名和核心地址，加这台设备的名字，不含配对密钥。
pub(super) fn ticket(code: &PairingCode, device_name: &str) -> String {
    json!({
        "server": {
            "endpoint_id": code.server_id,
            "relays": code.relays,
            "direct_addrs": code.direct_addrs,
        },
        "base_domain": code.base_domain,
        "core_url": code.core_url,
        "device_name": device_name,
    })
    .to_string()
}
