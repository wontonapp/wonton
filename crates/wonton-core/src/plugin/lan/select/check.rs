use std::net::IpAddr;

use wonton_protocol::LanChoice;

use crate::l10n;
use crate::plugin::languages::Languages;

use super::resolve::{locate, resolve};
use super::{Bound, Host, Problem};

/// 主人新的选择能不能用：写法不对是 `Err(Ok(说明))`（`invalid_input`），按它选不出地址是 `Err(Err(问题))`
/// （`lan_unavailable`）。
pub fn check_choice(
    host: &Host,
    choice: &LanChoice,
    langs: &Languages,
) -> Result<Vec<Bound>, Result<String, Problem>> {
    match choice {
        LanChoice::Unknown => {
            return Err(Ok(l10n::text(
                langs,
                "plugin-settings-lan-choice-unrecognized",
                &[],
            )));
        }
        LanChoice::Manual {
            interfaces,
            addresses,
        } => {
            if interfaces.is_empty() && addresses.is_empty() {
                return Err(Ok(l10n::text(
                    langs,
                    "plugin-settings-lan-no-selection",
                    &[],
                )));
            }
            if let Some(name) = interfaces
                .iter()
                .find(|n| !host.candidates.iter().any(|c| &c.name == *n))
            {
                return Err(Ok(l10n::text(
                    langs,
                    "plugin-settings-lan-interface-not-selectable",
                    &[("name", name.clone().into())],
                )));
            }
            let listed = |text: &String| {
                text.parse::<IpAddr>()
                    .is_ok_and(|ip| locate(host, ip).is_some())
            };
            if let Some(text) = addresses.iter().find(|t| !listed(t)) {
                return Err(Ok(l10n::text(
                    langs,
                    "plugin-settings-lan-address-not-selectable",
                    &[("address", text.clone().into())],
                )));
            }
        }
        LanChoice::Auto => {}
    }
    resolve(host, choice, None, None, langs)
        .map(|plan| plan.bind)
        .map_err(Err)
}
