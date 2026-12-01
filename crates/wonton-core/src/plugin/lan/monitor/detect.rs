//! 当场检测宿主网络：读主人的选择，选不出时用宣告地址或固定地址，都没有就报检测失败。

use wonton_protocol::{LanChoice, LanFailure};

use super::super::select::{self, Bound, Host, Plan, Problem};
use super::Detected;
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manager::{InstallError, PluginManager};

impl Detected {
    pub(super) fn summary(&self, langs: &Languages) -> String {
        let result = match &self.result {
            Ok(plan) if plan.has_announce() => format!(
                "{} → {}",
                super::super::grant::bound_text(&plan.bind, langs),
                super::super::grant::describe(plan, langs)
            ),
            Ok(plan) => super::super::grant::describe(plan, langs),
            Err(problem) => problem.message.clone(),
        };
        match &self.failure {
            Some(failure) => {
                let failed = l10n::text(
                    langs,
                    "plugin-settings-lan-detect-failed",
                    &[("failure", failure.as_str().into())],
                );
                format!("{result}（{failed}）")
            }
            None => result,
        }
    }
}

impl PluginManager {
    /// 当场检测一次，按主人的选择算出地址。Docker 连不上、读不了主人的选择时报错。
    pub(in crate::plugin) async fn detect_lan(
        &self,
        langs: &Languages,
    ) -> Result<Detected, InstallError> {
        let instance = &self.cfg.instance;
        let network = self
            .lan
            .detector
            .detect(&self.engine, &instance.lan_probe(), instance.core_labels())
            .await?;
        let choice = self.store.lan_choice()?.unwrap_or(LanChoice::Auto);
        let fixed = self.lan.fixed.as_deref();
        let announce = self.lan.announce.as_deref();
        let network = match network {
            Ok(network) => network,
            Err(failure) => {
                let result = match (announce, fixed) {
                    (Some(announce), _) => Ok(select::announced(announce)),
                    (None, Some(fixed)) => Ok(Plan {
                        bind: fixed
                            .iter()
                            .map(|&ip| Bound {
                                ip,
                                interface: None,
                            })
                            .collect(),
                        announce: fixed.to_vec(),
                    }),
                    (None, None) => Err(Problem::new(
                        LanFailure::DetectionFailed,
                        l10n::text(
                            langs,
                            "plugin-settings-lan-detect-failed",
                            &[("failure", failure.as_str().into())],
                        ),
                    )),
                };
                return Ok(Detected {
                    failure: Some(failure),
                    host: Host::default(),
                    result,
                });
            }
        };
        let host = select::classify(&network, &self.engine.bridges().await?, langs);
        let result = select::resolve(&host, &choice, fixed, announce, langs);
        Ok(Detected {
            failure: None,
            host,
            result,
        })
    }
}
