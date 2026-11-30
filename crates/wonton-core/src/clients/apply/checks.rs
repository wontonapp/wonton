//! 打开入口前的检查：插件还在不在、容器和域名齐不齐、验证方式能用不能用。

use super::{ApplyError, error, keyed};
use crate::clients::state::Kind;
use crate::gateway::Gateway;
use crate::plugin::clients_entry::SetupCheck;
use crate::plugin::manager::{ClientPlugin, Route};
use crate::plugin::manifest::PluginId;
use wonton_protocol::{CertificateState, ClientsFailure};

pub(super) fn find_client(gateway: &Gateway, id: &PluginId) -> Result<ClientPlugin, ApplyError> {
    gateway
        .plugins
        // 入口接口只控制 HTTP；TCP 开关由各自协议处理。
        .client_plugins()
        .map_err(|message| error(ClientsFailure::PluginUnavailable, message))?
        .into_iter()
        .find(|client| client.id == *id && (client.http || client.guests))
        .ok_or_else(|| {
            keyed(
                ClientsFailure::PluginUnavailable,
                "clients-switch-not-found",
                vec![("plugin", id.to_string())],
            )
        })
}

pub(super) async fn check_can_open(
    gateway: &Gateway,
    client: &ClientPlugin,
    kind: Kind,
) -> Result<(), ApplyError> {
    let entry = gateway.entry.as_ref().ok_or_else(|| {
        error(
            ClientsFailure::CoreNotInContainer,
            "clients-switch-container",
        )
    })?;
    if !entry.core_in_container() {
        return Err(error(
            ClientsFailure::CoreNotInContainer,
            "clients-switch-container",
        ));
    }

    let domain = gateway
        .domain
        .as_ref()
        .ok_or_else(|| error(ClientsFailure::Conflict, "clients-switch-domain"))?;
    let view = domain.view().await.map_err(|cause| {
        keyed(
            ClientsFailure::PluginUnavailable,
            "clients-switch-domain-read",
            vec![("error", format!("{cause:#}"))],
        )
    })?;
    let suffix = match view.suffix {
        Some(suffix) if certificate_ready(&view.certificate) => suffix,
        _ => return Err(error(ClientsFailure::Conflict, "clients-switch-domain")),
    };

    if kind == Kind::Lan {
        crate::clients::lan_forward::check_open(gateway, entry, &suffix).await?;
    }

    let route = gateway
        .plugins
        .route(&client.id.slug(), "/")
        .ok_or_else(|| {
            keyed(
                ClientsFailure::PluginUnavailable,
                "clients-switch-no-route",
                vec![("plugin", client.id.to_string())],
            )
        })?;
    if route.guests && !route.web_serving {
        return Err(service_down(client));
    }
    check_auth(gateway, client, &route).await?;

    if kind == Kind::Public && !gateway.public_ingress_configured {
        return Err(error(ClientsFailure::Conflict, "clients-switch-ingress"));
    }
    Ok(())
}

/// 入口的验证方式现在能不能用：`app` 看应用注册完没有，`credentials` 看有没有发过密码。
async fn check_auth(
    gateway: &Gateway,
    client: &ClientPlugin,
    route: &Route,
) -> Result<(), ApplyError> {
    match (&route.clients, route.guests) {
        (Some(http), _) => {
            if http.upstream.is_none() {
                return Err(service_down(client));
            }
            if http.http.auth.app.is_some() {
                match gateway
                    .plugins
                    .clients_setup_done(&client.id, http, gateway.notices.as_ref())
                    .await
                {
                    SetupCheck::Done => {}
                    SetupCheck::Pending => {
                        return Err(error(ClientsFailure::SetupPending, "clients-switch-setup"));
                    }
                    SetupCheck::Unavailable => {
                        return Err(error(
                            ClientsFailure::PluginUnavailable,
                            "clients-switch-app-unavailable",
                        ));
                    }
                    SetupCheck::Undetermined(cause) => {
                        tracing::error!(plugin = %client.id, %cause, "检查客户端应用首次注册状态失败");
                        return Err(keyed(
                            ClientsFailure::PluginUnavailable,
                            "clients-switch-setup-check",
                            vec![("error", cause.to_string())],
                        ));
                    }
                }
            } else if http.http.auth.credentials.is_some()
                && !gateway.plugins.credentials_ready(&client.id)
            {
                return Err(error(
                    ClientsFailure::Conflict,
                    "clients-switch-credentials",
                ));
            }
        }
        // 只声明 `webui.guests`：只要求应用的网页服务在跑，没有验证方式可查。
        (None, true) => {
            if route.upstream.is_none() {
                return Err(service_down(client));
            }
        }
        (None, false) => {
            return Err(keyed(
                ClientsFailure::PluginUnavailable,
                "clients-switch-no-route",
                vec![("plugin", client.id.to_string())],
            ));
        }
    }
    Ok(())
}

fn service_down(client: &ClientPlugin) -> ApplyError {
    keyed(
        ClientsFailure::PluginUnavailable,
        "clients-switch-service-down",
        vec![("plugin", client.id.to_string())],
    )
}

pub(super) fn certificate_ready(certificate: &CertificateState) -> bool {
    matches!(
        certificate,
        CertificateState::Valid { .. } | CertificateState::Renewing { .. }
    )
}
