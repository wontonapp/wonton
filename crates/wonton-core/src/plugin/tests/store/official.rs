//! 官方索引：列出来的条目、许可证原样给壳、文件按索引核对。

use std::fs;

use serde_json::json;
use wonton_protocol::{InstallRequest, PluginTrust, StoreFailure};

use super::super::super::PluginId;
use super::super::super::gallery::Variant;
use super::super::super::package_files::sha256_hex;
use super::common::*;

#[tokio::test]
async fn official_plugins_come_from_the_index_and_are_checked_against_it() {
    let index = tempfile::tempdir().unwrap();
    write_index(index.path(), &compose("1.0.0", "nginx"), ICON);
    // 同一个来源再写一次：换掉旧的一项，不重复。
    write_index(index.path(), &compose("1.0.0", "nginx"), ICON);
    let bed = bed(index.path(), false).await;
    let m = &bed.m;

    let listing = m.store_listing(&zh(), false).await;
    let [item] = &listing.official.plugins[..] else {
        panic!("{listing:?}");
    };
    assert_eq!(
        (item.source.as_str(), item.trust),
        ("github:acme/hello", PluginTrust::Official)
    );
    assert_eq!(listing.official.problem, None);
    // 列出的图标能取到。
    let sha256 = item
        .icon
        .as_ref()
        .unwrap()
        .small
        .path
        .split('/')
        .nth(4)
        .unwrap()
        .to_owned();
    assert!(m.icon_png(&sha256, Variant::Small).await.unwrap().is_some());

    let (_, _, onboarding) = m.onboarding_store_listing(&zh()).await;
    assert!(onboarding[0].icon.is_some());

    // 不带版本、或者就是索引里的版本：官方的，没有“未审核”的提示，不用去 GitHub 取。
    let preview = m
        .preview_source("github:acme/hello@v1.0.0", &zh())
        .await
        .unwrap();
    assert_eq!(preview.trust, PluginTrust::Official);
    assert!(
        preview.notices.iter().all(|n| !n.emphasis),
        "{:?}",
        preview.notices
    );
    let request = InstallRequest {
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
    };
    m.install_source(&request).await.unwrap();
    let id = PluginId::parse("app.hello").unwrap();
    assert_eq!(
        m.installed_plugin(&id, &zh()).unwrap().trust,
        PluginTrust::Official
    );
    let listing = m.store_listing(&zh(), false).await;
    assert_eq!(
        listing.official.plugins[0].installed_version.as_deref(),
        Some("1.0.0")
    );
}
/// 许可证是后加的字段：旧的索引用没有它，照常列出（强制要求在 `plugin check-index`）。
#[tokio::test]
async fn an_index_entry_without_a_license_still_lists() {
    let index = tempfile::tempdir().unwrap();
    write_index(index.path(), &compose("1.0.0", "nginx"), ICON);
    let path = index.path().join("index.json");
    let mut raw: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let entry = raw["plugins"][0].as_object_mut().unwrap();
    entry.remove("license");
    entry.remove("license_url");
    fs::write(&path, raw.to_string()).unwrap();

    let bed = bed(index.path(), false).await;
    let listing = bed.m.store_listing(&zh(), false).await;
    let [item] = &listing.official.plugins[..] else {
        panic!("{listing:?}");
    };
    assert!(item.license.is_none());
}
/// 应用的许可证原文和全文地址原样给壳：商店条目、详情、安装确认页都有。
#[tokio::test]
async fn the_license_reaches_the_store_item_detail_and_preview() {
    let index = tempfile::tempdir().unwrap();
    let licensed = compose("1.0.0", "nginx").replace(
        "  permissions: []\n",
        "  license: LicenseRef-Acme-Eula\n  license_url: https://example.com/eula\n  permissions: []\n",
    );
    write_index(index.path(), &licensed, ICON);
    let bed = bed(index.path(), false).await;
    let m = &bed.m;

    for (license, url) in [
        ("LicenseRef-Acme-Eula", "https://example.com/eula"),
        // 一般 SPDX 许可证也一样带出去，不按有没有 LicenseRef 分。
        ("AGPL-3.0-only", "https://example.com/agpl"),
    ] {
        let c = licensed
            .replace("LicenseRef-Acme-Eula", license)
            .replace("https://example.com/eula", url);
        write_index(index.path(), &c, ICON);
        let listing = m.store_listing(&zh(), true).await;
        let [item] = &listing.official.plugins[..] else {
            panic!("{listing:?}");
        };
        assert_eq!(item.license.as_deref(), Some(license));
        assert_eq!(item.license_url.as_deref(), Some(url));

        let detail = m.store_plugin("github:acme/hello", &zh()).await.unwrap();
        assert_eq!(detail.license.as_deref(), Some(license));
        assert_eq!(detail.license_url.as_deref(), Some(url));

        let preview = m.preview_source("github:acme/hello", &zh()).await.unwrap();
        assert_eq!(preview.license.as_deref(), Some(license));
        assert_eq!(preview.license_url.as_deref(), Some(url));
    }
}
#[tokio::test]
async fn files_that_do_not_match_the_index_are_refused() {
    let index = tempfile::tempdir().unwrap();
    write_index(index.path(), &compose("1.0.0", "nginx"), ICON);
    // 图标的文件被换了。
    fs::write(
        index.path().join("blobs").join(sha256_hex(ICON.as_bytes())),
        "<svg/>",
    )
    .unwrap();
    let bed = bed(index.path(), false).await;
    let m = &bed.m;
    let err = m
        .preview_source("github:acme/hello", &zh())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "invalid_input", "{err}");

    // compose 和 files 里记的对不上：这一项不列出，原因告诉主人。
    let other = compose("1.0.0", "evil");
    let mut raw: serde_json::Value =
        serde_json::from_slice(&fs::read(index.path().join("index.json")).unwrap()).unwrap();
    raw["plugins"][0]["compose"] = json!(other);
    fs::write(index.path().join("index.json"), raw.to_string()).unwrap();
    let listing = m.store_listing(&zh(), false).await;
    assert!(listing.official.plugins.is_empty());
    assert_eq!(listing.official.unreadable[0].source, "github:acme/hello");

    // 清单有核心不认的字段：同样告诉主人是哪一个、为什么。
    let unknown =
        compose("1.0.0", "nginx").replace("x-wonton:\n", "x-wonton:\n  category: music\n");
    let mut raw: serde_json::Value =
        serde_json::from_slice(&fs::read(index.path().join("index.json")).unwrap()).unwrap();
    raw["plugins"][0]["compose"] = json!(unknown);
    raw["plugins"][0]["files"]["docker-compose.yml"] = json!(sha256_hex(unknown.as_bytes()));
    fs::write(index.path().join("index.json"), raw.to_string()).unwrap();
    let listing = m.store_listing(&zh(), false).await;
    assert!(listing.official.plugins.is_empty());
    assert_eq!(listing.official.problem, None);
    assert!(listing.official.unreadable[0].reason.contains("category"));

    // 格式比核心新：读不懂，照实说明。
    fs::write(
        index.path().join("index.json"),
        r#"{"format": 2, "plugins": []}"#,
    )
    .unwrap();
    let listing = m.store_listing(&zh(), false).await;
    assert_eq!(
        listing.official.problem.unwrap().reason,
        StoreFailure::IndexTooNew
    );

    fs::write(index.path().join("index.json"), "不是 JSON").unwrap();
    let listing = m.store_listing(&zh(), false).await;
    assert_eq!(
        listing.official.problem.unwrap().reason,
        StoreFailure::InvalidIndex
    );
}
