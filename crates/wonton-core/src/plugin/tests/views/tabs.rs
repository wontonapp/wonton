//! 已安装列表带插件的标签页，标签标题按请求语言选。

use axum::{Router, routing::get};
use tokio::net::TcpListener;
use wonton_protocol::TabLayout;

use super::super::super::fake_docker::FakeDocker;
use super::super::super::gallery::Variant;
use super::super::super::languages::Languages;
use super::super::super::package::PluginPackage;
use super::super::super::package_files::{PackageFiles, sha256_hex};
use super::super::manager::manager_with;
use super::super::package;
use super::common::*;

#[tokio::test]
async fn installed_plugins_carry_tabs_and_choose_the_requested_title_language() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new()
                .route("/", get(|| async { "ok" }))
                .route("/home", get(|| async { "ok" })),
        )
        .await
        .unwrap();
    });
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    let yaml = package(
        "  web:\n    image: nginx:1.27",
        &format!(
            "  webui: {{service: web, port: {port}, path: /home, cross_origin_isolated: true}}\n  tabs:\n    - id: feed\n      title: {{zh: 动态, en: Feed}}\n      icon: tabs/feed.svg\n      icon_selected: tabs/feed-selected.svg\n      path: /feed\n      layout: edge-to-edge\n  permissions: []"
        ),
    )
    .replace("id: app.test", "id: app.tabs")
    .replace("{zh: 测试, en: Test}", "{zh: 标签, en: Tabs}");
    let tabs_package = PluginPackage::with_files(
        &yaml,
        PackageFiles::from([
            ("tabs/feed.svg".to_owned(), TAB_ICON.as_bytes().to_vec()),
            (
                "tabs/feed-selected.svg".to_owned(),
                TAB_ICON_SELECTED.as_bytes().to_vec(),
            ),
        ]),
        &super::langs(),
    )
    .unwrap();
    manager
        .install_package(tabs_package, &[], super::langs())
        .await
        .unwrap();

    let root_yaml = package(
        "  web:\n    image: nginx:1.27",
        &format!("  icon: icon.svg\n  webui: {{service: web, port: {port}}}\n  permissions: []"),
    )
    .replace("id: app.test", "id: app.root");
    let root = PluginPackage::with_files(
        &root_yaml,
        PackageFiles::from([("icon.svg".to_owned(), ICON.as_bytes().to_vec())]),
        &super::langs(),
    )
    .unwrap();
    manager
        .install_package(root, &[], super::langs())
        .await
        .unwrap();

    let english = manager.installed(&Languages::from_header(Some("en-US")));
    let plugin = english
        .plugins
        .iter()
        .find(|plugin| plugin.id == "app.tabs")
        .unwrap_or_else(|| panic!("{english:?}"));
    let [tab] = &plugin.tabs[..] else {
        panic!("{plugin:?}")
    };
    assert_eq!(tab.title, "Feed");
    assert_eq!(tab.path, "/feed");
    assert_eq!(tab.layout, TabLayout::EdgeToEdge);
    assert!(plugin.cross_origin_isolated);
    assert!(
        plugin
            .web_url
            .as_ref()
            .is_some_and(|url| url.ends_with("/home"))
    );
    let root = english
        .plugins
        .iter()
        .find(|plugin| plugin.id == "app.root")
        .unwrap();
    assert_eq!(
        root.web_url.as_deref(),
        Some("http://app-root.wonton.localhost:8080/")
    );
    assert!(!root.cross_origin_isolated);

    let chinese = manager.installed(&Languages::from_header(Some("zh")));
    let tabs_plugin = chinese
        .plugins
        .iter()
        .find(|plugin| plugin.id == "app.tabs")
        .unwrap();
    assert_eq!(tabs_plugin.tabs[0].title, "动态");
    let sha = sha256_hex(TAB_ICON.as_bytes());
    assert!(
        manager
            .icon_png(&sha, Variant::TabSmall)
            .await
            .unwrap()
            .is_some()
    );
}
