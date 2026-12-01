//! 卸载的门槛。

use std::sync::Arc;

use axum::Extension;
use hyper::HeaderMap;
use wonton_protocol::{Answer, CardChoice, Gate, PermissionItem};

use super::super::api::install_error;
use super::super::{Gateway, Person, TunnelPeer};
use super::cards::ask_admin;
use super::checks::permission_required;
use super::outcome::{GateOutcome, Outcome, ready};
use crate::l10n;
use crate::mcp::Draft;
use crate::plugin::{InstallError, PluginId};

/// 卸载的门槛：卡片按已装应用写，批准后执行 `run`。
pub(crate) async fn uninstall<R, F, Fut>(
    gateway: &Arc<Gateway>,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
    person: &Person,
    id: &PluginId,
    run: F,
) -> GateOutcome<Outcome<R>>
where
    R: Send + 'static,
    F: FnOnce(Arc<Gateway>) -> Fut + Send + 'static,
    Fut: Future<Output = R> + Send,
{
    match gateway.permissions(person).install_apps {
        Gate::Allow => GateOutcome::Wait(ready(Outcome::Done(run(gateway.clone()).await))),
        wonton_protocol::Gate::AskAdmin => {
            let langs = gateway.plugins.owner_languages();
            let Some(installed) = gateway.plugins.installed_plugin(id, &langs) else {
                return GateOutcome::Stop(install_error(&InstallError::NotInstalled(
                    id.to_string(),
                )));
            };
            let draft = Draft {
                title: l10n::text(
                    &langs,
                    "chat-card-uninstall-title",
                    &[
                        ("requester", person.username.clone().into()),
                        ("title", installed.title.clone().into()),
                    ],
                ),
                lines: Vec::new(),
                choices: vec![
                    CardChoice {
                        answer: Answer::Approve,
                        label: l10n::text(&langs, "chat-choice-uninstall", &[]),
                        choice_id: None,
                    },
                    CardChoice {
                        answer: Answer::Reject,
                        label: l10n::text(&langs, "chat-choice-deny", &[]),
                        choice_id: None,
                    },
                ],
                scope: None,
                plugin_id: Some(id.to_string()),
                secret_inputs: Vec::new(),
                settings: None,
                category: None,
                permissions: Vec::new(),
                devices: Vec::new(),
            };
            ask_admin(gateway, peer, headers, draft, run)
        }
        _ => GateOutcome::Stop(permission_required(PermissionItem::InstallApps)),
    }
}
