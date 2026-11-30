use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, get, post, put};

use super::super::{Gateway, api, settings_api, store_api};

/// 插件管理这一组路由：装、看、升级、开关，都挂在 `/_wonton/api/plugins` 下。
pub(super) fn plugin_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .merge(plugin_lifecycle_routes())
        .route(
            "/_wonton/api/capabilities",
            get(super::super::capability_settings::list),
        )
        .route(
            "/_wonton/api/capabilities/{capability}",
            put(super::super::capability_settings::set_default),
        )
        .route(
            "/_wonton/api/plugins/{id}/capabilities",
            put(super::super::capability_settings::set_consumer),
        )
        .route(
            "/_wonton/api/plugins/{id}/bots/{bot}/capabilities",
            get(super::super::capability_settings::list_bot)
                .put(super::super::capability_settings::set_bot),
        )
        .route(
            "/_wonton/api/plugins/{id}/uninstall/preview",
            get(super::super::capability_settings::uninstall_preview),
        )
        .route(
            "/_wonton/api/plugins",
            get(api::list)
                .post(api::install)
                .layer(DefaultBodyLimit::max(api::MAX_UPLOAD_BYTES)),
        )
        .route(
            "/_wonton/api/plugins/preview",
            post(api::preview).layer(DefaultBodyLimit::max(api::MAX_UPLOAD_BYTES)),
        )
        .route(
            "/_wonton/api/plugins/{id}",
            get(api::detail).delete(api::uninstall),
        )
        .route("/_wonton/api/plugins/{id}/retry", post(api::retry))
        .route(
            &wonton_protocol::plugin_scope_path("{id}"),
            put(super::super::plugin_scope::scope),
        )
        .route(
            &wonton_protocol::plugin_settings_path("{id}"),
            get(super::super::plugin_settings::get).put(super::super::plugin_settings::set),
        )
        .route(
            &wonton_protocol::plugin_settings_preview_path("{id}"),
            post(super::super::plugin_settings::preview),
        )
        .route(
            "/_wonton/api/plugins/{id}/secrets",
            get(super::super::owner_secrets::list),
        )
        .route(
            "/_wonton/api/plugins/{id}/secrets/{name}",
            get(super::super::owner_secrets::value),
        )
        .route(
            "/_wonton/api/plugins/{id}/upgrade",
            post(api::upgrade).layer(DefaultBodyLimit::max(api::MAX_UPLOAD_BYTES)),
        )
        .route(
            "/_wonton/api/plugins/{id}/upgrade/preview",
            post(api::preview_upgrade).layer(DefaultBodyLimit::max(api::MAX_UPLOAD_BYTES)),
        )
        .route(
            "/_wonton/api/plugins/{id}/lan-webui",
            put(settings_api::set_lan_webui),
        )
        .route(
            "/_wonton/api/plugins/{id}/limits",
            put(settings_api::set_limits),
        )
        .route(
            "/_wonton/api/plugins/{id}/permissions/{permission}",
            put(api::set_plugin_permission),
        )
        .route(
            "/_wonton/api/plugins/{id}/secrets/{name}",
            put(settings_api::set_secret_input),
        )
        .route(
            "/_wonton/api/plugins/{id}/ask-every-update",
            put(settings_api::set_ask_every_update),
        )
        .route(
            "/_wonton/api/plugins/{id}/save-grants",
            delete(settings_api::revoke_save_grant),
        )
        .route("/_wonton/api/store", get(store_api::store))
        .route("/_wonton/api/store/plugin", get(store_api::store_plugin))
        .route(
            "/_wonton/api/store/sources",
            post(store_api::add_store_source).delete(store_api::remove_store_source),
        )
        .route("/_wonton/api/images/{sha256}/{file}", get(api::image))
}

fn plugin_lifecycle_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route(
            "/_wonton/api/plugins/{id}/start",
            post(super::super::plugin_start::start),
        )
        .route(
            "/_wonton/api/plugins/{id}/lifecycle",
            get(super::super::plugin_start::lifecycle),
        )
        .route(
            "/_wonton/api/plugins/{id}/stop",
            post(super::super::plugin_start::stop),
        )
}
