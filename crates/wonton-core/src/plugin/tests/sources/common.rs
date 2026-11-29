//! 各行为子模块共用的夹具：假的仓库、Docker 和管理器，清单、安装与升级请求的组装。

use std::sync::Arc;

use wonton_protocol::{InstallPreview, InstallRequest, UpgradeRequest};

use super::super::super::fake_docker::FakeDocker;
use super::super::super::github::GitHub;
use super::super::super::storefront::index::IndexEntry;
use super::super::super::{PluginId, PluginManager, PluginPackage};
use super::super::github::{FakeGitHub, zh};
use super::super::manager::manager_with;

pub(crate) const REPO: &str = "acme/hello";

pub(crate) fn hello(version: &str, manifest: &str) -> String {
    format!(
        "services:\n  web:\n    image: ghcr.io/acme/web:{version}\n    volumes: ['data:/data']\nvolumes:\n  data: {{}}\n\
         x-wonton:\n  spec: \"0.2\"\n  id: app.hello\n  version: {version}\n  kind: app\n  title: {{zh: 你好, en: Hello}}\n  \
         description: {{zh: 打个招呼, en: Say hi}}\n  permissions: []\n{manifest}"
    )
}

pub(crate) fn package(compose: &str) -> PluginPackage {
    PluginPackage::parse(compose, &super::langs()).unwrap()
}

pub(crate) fn secret(value: &str) -> wonton_protocol::SecretString {
    wonton_protocol::SecretString::new(value)
}

pub(crate) fn id() -> PluginId {
    PluginId::parse("app.hello").unwrap()
}

pub(crate) async fn manager() -> (
    FakeGitHub,
    FakeDocker,
    Arc<PluginManager>,
    tempfile::TempDir,
) {
    let (github, client): (FakeGitHub, GitHub) = FakeGitHub::start().await;
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir).with_github(client);
    (github, docker, Arc::new(m), dir)
}

pub(crate) fn texts(preview: &InstallPreview) -> Vec<&str> {
    preview.notices.iter().map(|n| n.text.as_str()).collect()
}

pub(crate) fn install_request(preview: &InstallPreview) -> InstallRequest {
    InstallRequest {
        scope: None,
        audience: None,
        devices: Vec::new(),
        source: preview.source.clone().unwrap(),
        digest: preview.digest.clone(),
        plan: preview.plan.clone(),
        grant: preview
            .permissions
            .iter()
            .filter(|p| !p.optional)
            .map(|p| p.permission.clone())
            .collect(),
        enabled_permissions: Vec::new(),
        secrets: Default::default(),
        settings: Default::default(),
        lan_webui: false,
        install_together: Vec::new(),
        connect_plugins: Vec::new(),
        remote_oauth: None,
    }
}

pub(crate) fn upgrade_request(preview: &InstallPreview) -> UpgradeRequest {
    UpgradeRequest {
        devices: Vec::new(),
        source: preview.source.clone(),
        digest: preview.digest.clone(),
        grant: preview
            .permissions
            .iter()
            .filter(|p| !p.optional)
            .map(|p| p.permission.clone())
            .collect(),
        enabled_permissions: Vec::new(),
        secrets: Default::default(),
        settings: Default::default(),
        lan_webui: false,
        connect_plugins: Vec::new(),
    }
}

/// 仓库 `repo` 里的第三方索引只列 `plugin_repo` 的这一个版本，返回插件的来源。
pub(crate) fn third_party_index(
    github: &FakeGitHub,
    repo: &str,
    plugin_repo: &str,
    version: &str,
) -> String {
    let compose = hello(version, "");
    let tag = format!("v{version}");
    let commit = github.publish(plugin_repo, &tag, &[("docker-compose.yml", &compose)]);
    let entry = IndexEntry::of(
        &package(&compose),
        &format!("github:{plugin_repo}"),
        &commit,
    )
    .unwrap();
    let index =
        serde_json::json!({"format": 1, "name": "朋友的插件", "plugins": [entry]}).to_string();
    github.publish_at_head(repo, &[("index.json", &index)]);
    format!("index+https://raw.githubusercontent.com/{repo}/HEAD/index.json#app.hello")
}

/// 带一项主人填写的密钥的清单，服务引用它的变量。
pub(crate) fn hello_with_input(version: &str, required: bool) -> String {
    let secrets = format!(
        "  secrets:\n    token:\n      input:\n        title: {{zh: 令牌, en: Token}}\n        url: https://example.com/keys\n        required: {required}\n"
    );
    format!(
        "services:\n  web:\n    image: ghcr.io/acme/web:{version}\n    environment:\n      TOKEN: ${{WONTON_SECRET_TOKEN}}\n\
         x-wonton:\n  spec: \"0.8\"\n  id: app.hello\n  version: {version}\n  kind: app\n  title: {{zh: 你好, en: Hello}}\n  \
         description: {{zh: 打个招呼, en: Say hi}}\n  permissions: []\n{secrets}"
    )
}

pub(crate) async fn preview_of(
    m: &Arc<PluginManager>,
    compose: &str,
) -> (wonton_protocol::InstallPreview, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let preview = m
        .preview_upload(
            PluginPackage::parse(compose, &super::langs()).unwrap(),
            &zh(),
        )
        .await
        .unwrap();
    (preview, dir)
}
