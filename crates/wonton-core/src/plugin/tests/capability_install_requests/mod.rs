//! 完整的提供方安装决定经公开来源 API 执行；失败不能留下部分安装或跨插件密钥。

use std::collections::BTreeMap;
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{Router, routing::get};
use serde_json::{Value, json};
use wonton_protocol::{InstallPreview, InstallRequest, InstallTogether, PluginScope, SecretString};

use super::super::fake_docker::FakeDocker;
use super::super::lan::{Detector, Lan};
use super::super::names::container_name;
use super::super::storefront::StoreConfig;
use super::super::storefront::index::IndexEntry;
use super::super::{InstallError, PluginManager, PluginPackage};
use super::capability_deps_install::id;
use super::github::FakeGitHub;
use super::lan::{add_default_bridge, binding, office};
use super::manager::manager_with;
use super::{env_of_container, langs, package};

mod compat;
mod nested;
mod recovery;
mod retry;
mod rollback;
mod validation;

const INPUT: &str =
    "  secrets:\n    token:\n      input:\n        title: {en: Token}\n        required: true\n";
const CREDENTIALS: &str = "      credentials:\n        issue: [credentials, issue, '{name}']\n        revoke: [credentials, revoke, '{name}']\n";
const PROVIDERS: [(&str, &str); 3] = [
    ("app.search", "x-acme.search"),
    ("app.ledger", "x-acme.ledger"),
    ("app.catalog", "x-acme.catalog"),
];

type Keys = Arc<Mutex<BTreeMap<(String, String), String>>>;

struct Bed {
    manager: Arc<PluginManager>,
    docker: FakeDocker,
    keys: Keys,
    web_port: u16,
    data: tempfile::TempDir,
    _index: tempfile::TempDir,
    _github: FakeGitHub,
}

fn provider(plugin: &str, capability: &str, web_port: u16) -> String {
    package(
        "  api:\n    image: provider:1\n    environment:\n      TOKEN: ${WONTON_SECRET_TOKEN}\n      SOCKET: ${WONTON_PERMISSION_DOCKER_SOCKET:-off}\n    volumes: ['/var/run/docker.sock:/var/run/docker.sock']\n    healthcheck: {test: [CMD, 'true']}\n",
        &format!(
            "  permissions: [network.lan]\n  optional_permissions:\n    docker.socket:\n      off_loss: {{en: No container access, zh: 无法访问容器}}\n  webui: {{service: api, port: {web_port}, sso: none}}\n  lan:\n    ports: [{{service: api, port: {web_port}}}]\n{INPUT}  provides:\n    {capability}:\n      service: api\n      port: 8080\n{CREDENTIALS}"
        ),
    )
    .replace("spec: '0.5'", "spec: '0.11'")
    .replace("id: app.test", &format!("id: {plugin}"))
}

fn consumer(plugin: &str, requires: &[&str]) -> String {
    package(
        "  web:\n    image: consumer:1\n    environment:\n      TOKEN: ${WONTON_SECRET_TOKEN}\n      URL: ${WONTON_X_ACME_SEARCH_URL}\n      KEY: ${WONTON_X_ACME_SEARCH_KEY}\n",
        &format!("  permissions: []\n{INPUT}  requires: [{}]\n", requires.join(", ")),
    )
    .replace("spec: '0.5'", "spec: '0.11'")
    .replace("id: app.test", &format!("id: {plugin}"))
}

fn record_credentials(docker: &FakeDocker) -> Keys {
    let keys = Keys::default();
    let issued = keys.clone();
    docker.on_exec(move |container, argv, stdin| {
        let mut keys = issued.lock().unwrap();
        match argv {
            [command, action, name] if command == "credentials" && action == "issue" => {
                keys.insert(
                    (container.to_owned(), name.clone()),
                    String::from_utf8_lossy(stdin).trim().to_owned(),
                );
            }
            [command, action, name] if command == "credentials" && action == "revoke" => {
                keys.remove(&(container.to_owned(), name.clone()));
            }
            _ => return (2, String::new()),
        }
        (0, String::new())
    });
    keys
}

async fn bed() -> Bed {
    let web = super::egress::serve(Router::new().route("/", get(|| async { "ready" }))).await;
    let index = tempfile::tempdir().unwrap();
    for (plugin, capability) in PROVIDERS {
        let compose = provider(plugin, capability, web.port());
        let package = PluginPackage::parse(&compose, &langs()).unwrap();
        let source = format!("github:acme/{}", plugin.strip_prefix("app.").unwrap());
        IndexEntry::of(&package, &source, &"c".repeat(40))
            .unwrap()
            .write_to(index.path(), &package)
            .unwrap();
    }
    let (github, client) = FakeGitHub::start().await;
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let keys = record_credentials(&docker);
    let data = tempfile::tempdir().unwrap();
    let lan = Lan::new(Detector::Fixed(Arc::new(Mutex::new(Ok(office())))), None);
    let manager = manager_with(engine, &data)
        .with_github(client)
        .with_lan(lan)
        .with_store(StoreConfig {
            index_dir: Some(index.path().to_owned()),
            community: false,
        });
    Bed {
        manager: Arc::new(manager),
        docker,
        keys,
        web_port: web.port(),
        data,
        _index: index,
        _github: github,
    }
}

fn request(preview: InstallPreview, token: &str) -> InstallRequest {
    InstallRequest {
        source: preview.source.unwrap(),
        digest: preview.digest,
        plan: preview.plan,
        audience: None,
        scope: None,
        grant: preview
            .permissions
            .iter()
            .filter(|p| !p.optional)
            .map(|p| p.permission.clone())
            .collect(),
        enabled_permissions: Vec::new(),
        secrets: [("token".to_owned(), SecretString::new(token))].into(),
        settings: Default::default(),
        devices: Vec::new(),
        lan_webui: false,
        install_together: Vec::new(),
        connect_plugins: Vec::new(),
        remote_oauth: None,
    }
}

async fn transaction(bed: &Bed, plugin: &str, requires: &[&str]) -> InstallRequest {
    let package = PluginPackage::parse(&consumer(plugin, requires), &langs()).unwrap();
    let preview = bed.manager.preview_upload(package, &langs()).await.unwrap();
    let missing = preview.missing_requires.clone();
    let mut outer = request(preview, "consumer-token");
    for capability in missing {
        let candidate = capability.providers.first().expect("official provider");
        let preview = bed
            .manager
            .preview_source(&candidate.source, &langs())
            .await
            .unwrap();
        outer.install_together.push(InstallTogether {
            id: candidate.id.clone(),
            request: request(preview, &format!("{}-token", candidate.id)),
        });
    }
    outer
}

fn stored_secrets(bed: &Bed, plugin: &str) -> Option<BTreeMap<String, Vec<u8>>> {
    bed.manager.store.secrets().load(&id(plugin)).unwrap()
}

fn connections(bed: &Bed) -> Value {
    let path = bed
        .data
        .path()
        .join("plugins/capabilities/connections.json");
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => json!({
            "defaults": {}, "selected": {}, "providers": [], "connections": []
        }),
        Err(error) => panic!("{error}"),
    }
}

async fn install_existing_search(bed: &Bed) {
    let preview = bed
        .manager
        .preview_source("github:acme/search", &langs())
        .await
        .unwrap();
    bed.manager
        .install_source(&request(preview, "existing-provider-token"))
        .await
        .unwrap();
    let kept = transaction(bed, "app.kept", &["x-acme.search"]).await;
    assert!(kept.install_together.is_empty());
    bed.manager.install_source(&kept).await.unwrap();
}
