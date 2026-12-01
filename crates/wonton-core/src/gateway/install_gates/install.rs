//! 按来源和按上传包安装的门槛。

use std::sync::Arc;

use axum::Extension;
use axum::response::Response;
use hyper::HeaderMap;
use wonton_protocol::{Gate, PermissionItem};

use super::super::api::install_error;
use super::super::api_switch;
use super::super::install_gate_cards::{admin_cards, filled_lines, source_admin_cards};
use super::super::install_gate_checks;
use super::super::{Gateway, Person, TunnelPeer};
use super::cards::send_cards;
use super::checks::permission_required;
use super::outcome::{GateOutcome, Outcome, ready};
use crate::l10n;
use crate::plugin::InstallError;

/// 按来源安装的门槛：卡片内容按预览写，批准后执行 `run`。要管理员批时先按 [`install_gate_checks`]
/// 核对请求；执行按请求里同一个摘要取包，和卡片上的不一致就停。
pub(crate) async fn install_source<F, Fut>(
    gateway: &Arc<Gateway>,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
    person: &Person,
    request: &wonton_protocol::InstallRequest,
    run: F,
) -> GateOutcome<Outcome<Response>>
where
    F: FnOnce(Arc<Gateway>) -> Fut + Send + 'static,
    Fut: Future<Output = Response> + Send,
{
    match gateway.permissions(person).install_apps {
        Gate::Allow => GateOutcome::Wait(ready(Outcome::Done(run(gateway.clone()).await))),
        Gate::AskAdmin => {
            if install_gate_checks::install_changes_permissions(request) {
                return GateOutcome::Stop(permission_required(PermissionItem::Owner));
            }
            let langs = gateway.plugins.owner_languages();
            let cards = async {
                let preview = gateway
                    .plugins
                    .preview_source(&request.source, &langs)
                    .await?;
                install_gate_checks::matches_install_preview(
                    &preview,
                    &request.digest,
                    &request.plan,
                    &langs,
                )?;
                let (first, second) =
                    source_admin_cards(gateway, request, &preview, &langs).await?;
                Ok::<_, InstallError>((first, second, preview.title))
            };
            match cards.await {
                Ok((first, second, title)) => {
                    let success = l10n::text(
                        &langs,
                        "chat-install-done",
                        &[("title", title.as_str().into())],
                    );
                    send_cards(gateway, peer, headers, (first, second, success, None), run)
                }
                Err(e) => GateOutcome::Stop(install_error(&e)),
            }
        }
        _ => GateOutcome::Stop(permission_required(PermissionItem::InstallApps)),
    }
}

/// 上传插件包安装的门槛：卡片按包的预览写，批准后执行 `run`（装的是同一份包）。`changes` 是查询串
/// 要打开可选权限或局域网开关，要管理员批的人不能这样装（ADR-0057）。
pub(crate) async fn install_upload<F, Fut>(
    gateway: &Arc<Gateway>,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
    person: &Person,
    (package, selected, changes): (&crate::plugin::PluginPackage, &[String], bool),
    run: F,
) -> GateOutcome<Outcome<Response>>
where
    F: FnOnce(Arc<Gateway>) -> Fut + Send + 'static,
    Fut: Future<Output = Response> + Send,
{
    match gateway.permissions(person).install_apps {
        Gate::Allow => GateOutcome::Wait(ready(Outcome::Done(run(gateway.clone()).await))),
        Gate::AskAdmin => {
            if changes {
                return GateOutcome::Stop(permission_required(PermissionItem::Owner));
            }
            let langs = gateway.plugins.owner_languages();
            let cards = async {
                let preview = gateway
                    .plugins
                    .preview_upload(package.clone(), &langs)
                    .await?;
                install_gate_checks::installable(&preview)?;
                let (mut first, second) = admin_cards(&preview, selected, (false, &[]), &langs)?;
                let secrets = api_switch::secrets(headers)?;
                let settings = api_switch::settings(headers)?;
                first
                    .lines
                    .extend(filled_lines(&preview, secrets.keys(), &settings, &langs));
                Ok::<_, InstallError>((first, second, preview.title))
            };
            match cards.await {
                Ok((first, second, title)) => {
                    let success = l10n::text(
                        &langs,
                        "chat-install-done",
                        &[("title", title.as_str().into())],
                    );
                    send_cards(gateway, peer, headers, (first, second, success, None), run)
                }
                Err(e) => GateOutcome::Stop(install_error(&e)),
            }
        }
        _ => GateOutcome::Stop(permission_required(PermissionItem::InstallApps)),
    }
}
