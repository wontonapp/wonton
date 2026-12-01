//! 升级的门槛和要发的卡。

use std::sync::Arc;

use axum::Extension;
use axum::response::Response;
use hyper::HeaderMap;
use wonton_protocol::{Gate, PermissionItem};

use super::super::api::install_error;
use super::super::install_gate_cards::{admin_cards, filled_lines};
use super::super::install_gate_checks::{self, Installed, RecordState, UpgradeAsk};
use super::super::{Gateway, Person, TunnelPeer};
use super::cards::send_cards;
use super::checks::permission_required;
use super::outcome::{GateOutcome, Outcome, ready};
use crate::l10n;
use crate::mcp::Draft;
use crate::plugin::languages::Languages;
use crate::plugin::{InstallError, PluginId, UpgradeTo};

/// 升级的门槛：卡片内容按升级预览写，批准后执行 `run`。预览按请求带的可选项全集算生效集，
/// 要管理员批时它必须和装着的一样（[`install_gate_checks::upgrade_changes_permissions`]）。
pub(crate) async fn upgrade<F, Fut>(
    gateway: &Arc<Gateway>,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
    person: &Person,
    id: &PluginId,
    ask: UpgradeAsk,
    run: F,
) -> GateOutcome<Outcome<Response>>
where
    F: FnOnce(Arc<Gateway>) -> Fut + Send + 'static,
    Fut: Future<Output = Response> + Send,
{
    match gateway.permissions(person).install_apps {
        Gate::Allow => GateOutcome::Wait(ready(Outcome::Done(run(gateway.clone()).await))),
        Gate::AskAdmin => {
            let langs = gateway.plugins.owner_languages();
            match upgrade_cards(gateway, id, ask, &langs).await {
                Ok((first, second, version, state)) => {
                    let success = l10n::text(
                        &langs,
                        "chat-update-done",
                        &[("version", version.as_str().into())],
                    );
                    let cards = (first, second, success, Some(id.to_string()));
                    let id = id.clone();
                    let checked = move |gateway: Arc<Gateway>| async move {
                        let langs = gateway.plugins.owner_languages();
                        match state.still(&gateway.plugins, &id, &langs) {
                            Ok(()) => run(gateway).await,
                            Err(e) => install_error(&e),
                        }
                    };
                    send_cards(gateway, peer, headers, cards, checked)
                }
                Err(response) => GateOutcome::Stop(response),
            }
        }
        _ => GateOutcome::Stop(permission_required(PermissionItem::InstallApps)),
    }
}

/// 升级要发的卡：先核对摘要、能不能装、改没改权限，再按预览和记录里的 NVMe 写。另给发卡时的
/// [`RecordState`]，执行前再比一次。
#[expect(
    clippy::result_large_err,
    reason = "网关的错误响应都是同一个大小，这条函数不做拆分"
)]
async fn upgrade_cards(
    gateway: &Gateway,
    id: &PluginId,
    mut ask: UpgradeAsk,
    langs: &Languages,
) -> Result<(Draft, Option<Draft>, String, RecordState), Response> {
    let failed = |error: InstallError| install_error(&error);
    let (record, state) = RecordState::read(&gateway.plugins, id, langs).map_err(failed)?;
    let installed = Installed::of(&record, langs).map_err(failed)?;
    let to = std::mem::replace(&mut ask.to, UpgradeTo::Offered);
    let preview = gateway
        .plugins
        .preview_upgrade(id, to, ask.enabled.as_deref(), langs)
        .await
        .map_err(failed)?;
    if ask
        .digest
        .as_deref()
        .is_some_and(|digest| digest != preview.digest)
    {
        return Err(failed(install_gate_checks::changed_upgrade(
            &preview, id, langs,
        )));
    }
    // 先看装不装得了：设备列表读不到时是 `device_unavailable`，不是换了设备要主人。
    install_gate_checks::installable(&preview).map_err(failed)?;
    if install_gate_checks::upgrade_changes_permissions(&preview, &installed, &ask) {
        return Err(permission_required(PermissionItem::Owner));
    }
    let kept = install_gate_checks::kept_nvme(&preview, &record);
    let (mut first, second) =
        admin_cards(&preview, &ask.devices, (true, &kept), langs).map_err(failed)?;
    first
        .lines
        .extend(filled_lines(&preview, &ask.secrets, &ask.settings, langs));
    Ok((first, second, preview.version, state))
}
