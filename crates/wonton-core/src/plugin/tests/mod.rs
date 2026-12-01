//! 插件包与部署计划的契约测试：规范里写的规则在这里逐条验证。

pub(super) use super::InstallError;
use super::UpgradeTo;
pub(super) use super::check_element_call;
pub(super) use super::dependencies;
pub(super) use super::docker;
use super::languages;
use super::manifest::{Permission, PluginId};
use super::package::{PackageError, PluginPackage};
pub(super) use super::render;
use super::render::{RenderError, dry_run};

mod agent_models;
mod bot_ai_levels;
mod bot_avatars;
mod bot_lifecycle;
mod bot_web;
mod bots;
mod c17_credentials;
mod capability_bots;
mod capability_deps_install;
mod capability_host_network;
mod capability_install_requests;
mod capability_lifecycle;
mod capability_manifest;
mod capability_optional_lifecycle;
mod chat_layout;
mod check;
mod clients_labels;
mod clients_manifest_package;
mod configs;
mod configs_docker;
mod contacts;
mod device_detail;
mod device_host;
mod device_recovery;
mod devices;
mod devices_docker;
mod docker_timeouts;
mod egress;
mod egress_manifest;
mod egress_plugin;
mod egress_plugin_docker;
mod egress_probe;
mod egress_relay;
mod egress_switch;
mod example_packages;
mod external_url;
mod friend_namespace;
mod github;
mod gpu;
mod gpu_docker;
mod gpu_images;
mod gpu_vendor;
mod guide_backend_health;
mod guide_backend_health_docker;
mod health;
mod health_gate;
mod host_check;
mod host_facts;
mod host_name;
mod host_relay;
mod host_relay_docker;
mod injection;
mod install_failure;
mod install_l10n;
mod install_progress;
mod instances;
mod lan;
mod lan_announce;
mod lan_docker;
mod lan_ports;
mod lan_restart;
mod lan_webui;
mod leftovers;
mod limits;
mod manager;
mod manifest_errors;
mod manifest_remote;
mod manifest_rules;
mod matrix_rtc;
mod mcp_headers;
mod model_gateway_contract;
mod models;
mod models_route;
mod mounts;
mod names;
mod network_mode;
mod network_pool;
mod nvme_security_tests;
mod oidc;
mod optional_permissions;
mod owner;
mod people_languages;
mod personal_data_contract;
mod plugin_settings;
mod preinstall;
mod private_home;
mod private_home_docker;
mod privileges;
mod rebuild_resume;
mod render_drift;
mod resources;
mod runtime;
mod secrets;
mod service_order;
mod settings_l10n;
mod setup;
mod source_subdir;
mod sources;
mod start_recreate;
mod static_web;
mod static_web_files;
mod static_web_install;
mod static_web_storage;
mod stopped;
mod stopped_docker;
mod store;
mod store_install;
mod store_refresh;
mod tabs;
mod tunnel_ports;
mod tunnel_resolver;
mod upgrade;
mod upgrade_bot;
mod views;
mod views_l10n;
mod watch;
mod watch_docker;
mod webui_health;
mod webui_health_docker;
mod widget;

/// 测试里的请求语言：默认（英文）。断言的期望值用 [`crate::l10n::CATALOG`] 生成。
fn langs() -> crate::plugin::languages::Languages {
    crate::plugin::languages::Languages::default()
}

/// 目录里的一条消息（默认语言）。
fn message(id: &str, args: &[(&str, &str)]) -> String {
    let lang = crate::l10n::lang(&langs());
    let args: Vec<(&str, wonton_l10n::Arg<'_>)> =
        args.iter().map(|(k, v)| (*k, (*v).into())).collect();
    crate::l10n::CATALOG.format(lang, id, &args)
}

fn example(name: &str) -> PluginPackage {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/examples")
        .join(name);
    PluginPackage::load_dir(&dir, &langs()).unwrap()
}

fn package(services: &str, extra_manifest: &str) -> String {
    format!(
        "services:\n{services}\nx-wonton:\n  spec: '0.5'\n  id: app.test\n  version: 1.0.0\n  kind: app\n  \
         title: {{zh: 测试, en: Test}}\n  description: {{zh: 测试, en: Test}}\n{extra_manifest}"
    )
}

fn env_of(plan: &super::render::ContainerPlan) -> Vec<String> {
    plan.body.env.clone().unwrap_or_default()
}

/// 只回答安装时用到的端点：发现文档、登记客户端。`sso: oidc` 的插件装上时要连身份提供方。
pub(super) async fn fake_hydra() -> crate::oidc::Hydra {
    // 和 Hydra v26.2.0 实测的一样：授权、登出端点给浏览器地址，签发方和后台端点给内部地址。
    let public = |path: &str| format!("http://auth.wonton.localhost:8080{path}");
    let internal = |path: &str| format!("http://auth.wonton.internal:8080{path}");
    let discovery = serde_json::json!({
        "issuer": internal(""),
        "authorization_endpoint": public("/oauth2/auth"),
        "token_endpoint": internal("/oauth2/token"),
        "userinfo_endpoint": internal("/userinfo"),
        "jwks_uri": internal("/.well-known/jwks.json"),
        "revocation_endpoint": internal("/oauth2/revoke"),
        "end_session_endpoint": public("/oauth2/sessions/logout"),
    });
    let app = axum::Router::new()
        .route(
            "/.well-known/openid-configuration",
            axum::routing::get(move || async move { axum::Json(discovery) }),
        )
        .route(
            "/admin/clients/{id}",
            axum::routing::put(|| async { hyper::StatusCode::OK }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let config = crate::config::OidcProviderConfig {
        admin_url: format!("http://{addr}"),
        public_url: format!("http://{addr}"),
    };
    crate::oidc::Hydra::new(crate::http::HttpClient::new(), &config)
}

/// 假 Docker 里容器创建时的环境变量：名字 → 值。
fn env_of_container(
    docker: &super::fake_docker::FakeDocker,
    container: &str,
) -> std::collections::BTreeMap<String, String> {
    docker
        .env(container)
        .iter()
        .filter_map(|e| e.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn render_err(yaml: &str) -> String {
    let pkg = PluginPackage::parse(yaml, &langs()).expect("包结构合法");
    match dry_run(&pkg, &langs()) {
        Ok(_) => panic!("渲染应失败"),
        Err(e) => e.to_string(),
    }
}
