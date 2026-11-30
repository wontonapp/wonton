use std::sync::Arc;

use axum::middleware;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use hyper::{HeaderMap, StatusCode};

use crate::l10n;

use super::super::{
    Gateway, api, bots, core_upgrade, devices, files, matrix, model_settings, onboarding, pages,
    push, relays_api, settings_api, sso,
};
use super::{
    bot_pages::bot_page_routes,
    chains::chain_routes,
    confirmations::confirmation_routes,
    friends::friend_routes,
    link_preview::link_preview_routes,
    me::me_routes,
    members::member_routes,
    peers::peer_routes,
    plugins::plugin_routes,
    roles::role_routes,
    session::{home, login, login_page, logout, reject_cross_site_writes},
    sharing::sharing_routes,
};

#[allow(clippy::too_many_lines, reason = "路由表，一个接口一行")]
pub fn routes(gateway: Arc<Gateway>) -> Router {
    Router::new()
        .route("/", get(home))
        .route(
            "/_wonton/health",
            get(|| async { Json(serde_json::json!({"status": "ok"})) }),
        )
        .route("/_wonton/login", get(login_page).post(login))
        .route("/_wonton/logout", post(logout))
        .route("/_wonton/sso", get(sso::start))
        .route("/_wonton/oidc/login", get(sso::oidc_login))
        .route("/_wonton/oidc/consent", get(sso::oidc_consent))
        .route("/_wonton/matrix/login-token", post(matrix::login_token))
        .route(
            wonton_protocol::MODEL_SETTINGS_PATH,
            get(model_settings::settings),
        )
        .route(
            "/_wonton/push/registration",
            put(push::register).delete(push::unregister),
        )
        .merge(plugin_routes())
        .merge(role_routes())
        .route(
            &wonton_protocol::bot_profile_path("{id}"),
            put(super::super::bot_profile::save),
        )
        .route(
            &wonton_protocol::bot_plugin_access_path("{id}", "{bot}", "{target}"),
            get(super::super::bot_plugin_access::bot_access)
                .put(super::super::bot_plugin_access::bot_access),
        )
        .route(
            wonton_protocol::SHARED_BOTS_PATH,
            get(super::super::shared_bots::get).post(bots::create_shared),
        )
        .merge(super::super::bot_contacts::routes())
        .merge(super::super::agent_models::routes())
        .route(
            "/_wonton/api/lan",
            get(settings_api::lan).put(settings_api::set_lan),
        )
        .route("/_wonton/api/storage", get(settings_api::storage))
        .route(
            "/_wonton/api/egress-proxy",
            get(settings_api::egress_proxy).put(settings_api::set_egress_proxy),
        )
        .route(
            "/_wonton/api/registry-mirror",
            get(super::super::registry_mirror::get).put(super::super::registry_mirror::put),
        )
        .route(
            "/_wonton/api/registry-mirror/test",
            post(super::super::registry_mirror::test),
        )
        .merge(me_routes())
        .merge(link_preview_routes())
        .merge(member_routes())
        .merge(bot_page_routes())
        .route(
            wonton_protocol::ONBOARDING_PATH,
            get(onboarding::get).put(onboarding::put),
        )
        .route(
            wonton_protocol::CORE_UPGRADE_PATH,
            get(core_upgrade::status)
                .post(core_upgrade::start)
                .delete(core_upgrade::cancel),
        )
        .route(
            wonton_protocol::CORE_UPGRADE_CHECK_PATH,
            post(core_upgrade::check),
        )
        .route("/_wonton/api/tunnel", get(devices::tunnel))
        .route(
            "/_wonton/api/relays",
            get(relays_api::get).put(relays_api::put),
        )
        .merge(peer_routes())
        .merge(super::super::clients_api::routes(gateway.clone()))
        .merge(friend_routes())
        .merge(sharing_routes())
        .route(
            "/_wonton/api/devices",
            get(devices::list).post(devices::add),
        )
        .route("/_wonton/api/devices/{id}", delete(devices::remove))
        .route("/_wonton/api/pairing-codes", post(devices::pairing_code))
        .route(
            "/_wonton/api/pairing-codes/first",
            post(devices::first_pairing_code),
        )
        .merge(confirmation_routes().merge(super::super::inbox::routes()))
        .merge(chain_routes())
        .merge(files::routes(gateway.clone()))
        .merge(super::super::media::routes(gateway.clone()))
        .fallback(|headers: HeaderMap| async move {
            let langs = api::languages(&headers);
            pages::error(
                StatusCode::NOT_FOUND,
                "not_found",
                &l10n::text(&langs, "gateway-not-found", &[]),
                &langs,
                pages::Format::of(&headers),
            )
        })
        .layer(middleware::from_fn_with_state(
            gateway.clone(),
            reject_cross_site_writes,
        ))
        .with_state(gateway)
}
