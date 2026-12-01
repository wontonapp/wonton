//! 改设置：先算出要不要主人确认重启，确认后再提交，保存成功的设置转成视图。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_l10n::l10n;
use wonton_protocol::{
    CoreError, EgressConfirmation, EgressProxySettings, EgressProxySource, EgressProxyUpdate,
    EgressRestart, PluginFailure, PluginProblem,
};

use super::super::PluginsLink;
use super::super::api::INSTALL_TIMEOUT;
use super::PATH;
use super::probe::{configured, probe_settled};
use super::view::current_of;
use crate::l10n::{CATALOG, language};

impl PluginsLink {
    /// `SaveEgressProxy`：第一次配上或彻底取消、又有插件要重启时先等主人确认，其余的直接改。
    pub(crate) fn save_egress(
        self: &Arc<Self>,
        address: &str,
        direct_cidrs: &str,
        use_plugin: bool,
    ) -> Result<(), CoreError> {
        let (update, restarts) = {
            let view = self.view.borrow();
            if view.egress.saving {
                return Err(CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "plugins-egress-save-in-progress"),
                });
            }
            let Some(current) = view.egress.current.as_ref() else {
                return Err(CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "plugins-egress-not-loaded"),
                });
            };
            planned(&current.settings, address, direct_cidrs, use_plugin)?
        };
        if restarts.is_empty() {
            self.put_egress(update);
        } else {
            self.view.send_modify(|view| {
                view.egress.confirmation = Some(EgressConfirmation {
                    restarts,
                    cancelling: !update.use_plugin && update.url.is_none(),
                    update,
                });
            });
        }
        Ok(())
    }

    /// `ConfirmEgressProxy`。
    pub(crate) fn confirm_egress(self: &Arc<Self>) -> Result<(), CoreError> {
        let mut confirmation = None;
        self.view
            .send_modify(|view| confirmation = view.egress.confirmation.take());
        let Some(confirmation) = confirmation else {
            return Err(CoreError::InvalidInput {
                reason: l10n!(CATALOG, language(), "plugins-egress-no-confirmation"),
            });
        };
        self.put_egress(confirmation.update);
        Ok(())
    }

    pub(crate) fn dismiss_egress_confirmation(&self) {
        self.view
            .send_modify(|view| view.egress.confirmation = None);
    }

    fn put_egress(self: &Arc<Self>, update: EgressProxyUpdate) {
        let generation = self.generation.load(Ordering::SeqCst);
        self.egress_epoch.fetch_add(1, Ordering::SeqCst);
        self.view.send_modify(|view| {
            view.egress.saving = true;
            view.egress.loading = false;
            view.egress.save_problem = None;
        });
        let link = Arc::clone(self);
        self.runtime.spawn(async move {
            let sent = match link.api() {
                Ok(api) => api.put(&PATH, &update, INSTALL_TIMEOUT).await,
                Err(problem) => Err(problem),
            };
            if !link.is_current(generation) {
                return;
            }
            match sent {
                Ok(settings) => {
                    let settled = probe_settled(&settings);
                    link.view.send_modify(|view| {
                        view.egress.saving = false;
                        view.egress.current = Some(current_of(settings));
                        view.egress.load_problem = None;
                    });
                    if !settled {
                        link.follow_egress();
                    }
                }
                Err(problem) => {
                    link.view.send_modify(|view| {
                        view.egress.saving = false;
                        view.egress.save_problem = Some(save_problem(problem));
                    });
                    // 要重启的插件可能变了（409 `changed`），下一次确认要用新的列表。
                    link.follow_egress();
                }
            }
            link.refresh_installed();
        });
    }
}

fn planned(
    settings: &EgressProxySettings,
    address: &str,
    direct_cidrs: &str,
    use_plugin: bool,
) -> Result<(EgressProxyUpdate, Vec<EgressRestart>), CoreError> {
    let address = address.trim();
    if settings.source == EgressProxySource::Env
        && (use_plugin || settings.url.as_deref().unwrap_or_default() != address)
    {
        return Err(CoreError::InvalidInput {
            reason: l10n!(CATALOG, language(), "plugins-egress-env-locked"),
        });
    }
    if use_plugin && !address.is_empty() {
        return Err(CoreError::InvalidInput {
            reason: l10n!(CATALOG, language(), "plugins-egress-plugin-and-address"),
        });
    }
    if use_plugin && settings.provider.is_none() {
        return Err(CoreError::NotReady {
            reason: l10n!(CATALOG, language(), "plugins-egress-plugin-not-installed"),
        });
    }
    let wanted = use_plugin || !address.is_empty();
    let restarts = if wanted == configured(settings) {
        Vec::new()
    } else {
        settings.restarts.clone()
    };
    let update = EgressProxyUpdate {
        url: (!address.is_empty()).then(|| address.to_owned()),
        direct_cidrs: direct_cidrs
            .split(|c: char| c == ',' || c == '，' || c.is_whitespace())
            .filter(|cidr| !cidr.is_empty())
            .map(str::to_owned)
            .collect(),
        restarts: restarts.iter().map(|plugin| plugin.id.clone()).collect(),
        use_plugin,
    };
    Ok((update, restarts))
}

/// 请求断开时核心照样做完（ADR-0023），这时不知道改好了没有。
fn save_problem(problem: PluginProblem) -> PluginProblem {
    if problem.reason != PluginFailure::TransportUnavailable {
        return problem;
    }
    PluginProblem {
        reason: problem.reason,
        min_version: None,
        message: l10n!(
            CATALOG,
            language(),
            "plugins-egress-save-uncertain",
            reason = problem.message
        ),
        settings: None,
    }
}
