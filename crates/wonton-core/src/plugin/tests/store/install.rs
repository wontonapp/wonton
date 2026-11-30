//! 本地索引里的子目录条目；安装失败后条目仍可查、商店仍提供安装。

use std::fs;

use wonton_protocol::{InstallRequest, PluginTrust};

use super::super::super::PluginId;
use super::common::*;

/// 本地索引里的子目录条目：列得出、装得上、能检查升级（完成标准 6）。
#[tokio::test]
async fn a_subdirectory_entry_is_listed_installed_and_checked_for_upgrades() {
    let index = tempfile::tempdir().unwrap();
    let source = "github:acme/hello/agents/codex";
    write_index_source(
        index.path(),
        &compose("0.1.0", "nginx"),
        ICON,
        source,
        &"a".repeat(40),
    );
    let bed = bed(index.path(), false).await;
    let m = &bed.m;

    let listing = m.store_listing(&zh(), false).await;
    let [item] = &listing.official.plugins[..] else {
        panic!("{listing:?}");
    };
    assert_eq!(item.source, source);
    assert_eq!(item.provider.as_deref(), Some("github.com/acme/hello"));
    assert_eq!(listing.official.problem, None);

    let preview = m.preview_source(source, &zh()).await.unwrap();
    assert_eq!(preview.trust, PluginTrust::Official);
    m.install_source(&InstallRequest {
        scope: None,
        audience: None,
        source: preview.source.unwrap(),
        digest: preview.digest,
        plan: preview.plan,
        grant: Vec::new(),
        enabled_permissions: Vec::new(),
        secrets: Default::default(),
        settings: Default::default(),
        devices: Vec::new(),
        lan_webui: false,
        install_together: Vec::new(),
        connect_plugins: Vec::new(),
        remote_oauth: None,
    })
    .await
    .unwrap();
    let id = PluginId::parse("app.hello").unwrap();
    assert_eq!(
        m.installed_plugin(&id, &zh()).unwrap().trust,
        PluginTrust::Official
    );

    // 新版本上架（同一个来源换一项）：升级检查能看到，不用 GitHub。
    write_index_source(
        index.path(),
        &compose("0.2.0", "nginx"),
        ICON,
        source,
        &"b".repeat(40),
    );
    let upgrade = m
        .preview_upgrade(&id, super::super::UpgradeTo::Offered, None, &zh())
        .await
        .unwrap();
    assert_eq!(upgrade.version, "0.2.0");
}
#[tokio::test]
async fn a_failed_install_stays_queryable_but_the_store_still_offers_installation() {
    let index = tempfile::tempdir().unwrap();
    write_index(index.path(), &compose("1.0.0", "nginx"), ICON);
    let bed = bed(index.path(), false).await;
    let id = PluginId::parse("app.hello").unwrap();
    let blocked = bed._dir.path().join("plugins/app.hello.json");
    fs::create_dir_all(&blocked).unwrap();
    let package = bed.m.fetch_source("github:acme/hello").await.unwrap();
    let error = bed.m.install_package(package, &[], zh()).await.unwrap_err();
    assert_eq!(error.kind(), "storage");
    let failure = bed.m.installed_plugin(&id, &zh()).unwrap();
    assert!(failure.install_failure.is_some());
    let detail = bed
        .m
        .store_plugin("github:acme/hello", &zh())
        .await
        .unwrap();
    assert!(detail.installed.is_none());
    assert!(detail.source.is_some());
    let listing = bed.m.store_listing(&zh(), false).await;
    assert!(listing.official.plugins[0].installed_version.is_none());
    fs::remove_dir(&blocked).unwrap();
    assert!(
        bed.m
            .preview_source("github:acme/hello", &zh())
            .await
            .is_ok()
    );
}
