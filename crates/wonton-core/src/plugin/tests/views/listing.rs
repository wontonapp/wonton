//! 已安装列表和详情带商店信息、按请求语言出文案，图标经内容哈希出的地址提供。

use wonton_protocol::{PluginKind, PluginState, PluginTrust};

use super::super::super::fake_docker::FakeDocker;
use super::super::super::gallery::Variant;
use super::super::super::languages::Languages;
use super::super::super::manifest::PluginId;
use super::super::super::package_files::sha256_hex;
use super::super::manager::manager_with;
use super::common::*;

#[tokio::test]
async fn installed_plugins_carry_store_info_and_serve_their_icons() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    m.install_package(photos(ICON), &[], super::langs())
        .await
        .unwrap();

    let list = m.installed(&english());
    let [plugin] = &list.plugins[..] else {
        panic!("{list:?}")
    };
    assert_eq!(plugin.title, "Photos");
    assert_eq!(plugin.subtitle.as_deref(), Some("Phone Photo Backup"));
    assert_eq!(plugin.kind, PluginKind::App);
    assert_eq!(plugin.trust, PluginTrust::Local);
    assert!(plugin.removable);
    assert!(
        matches!(plugin.status, PluginState::Running { .. }),
        "{:?}",
        plugin.status
    );
    let chinese = Languages::from_header(Some("zh"));
    assert_eq!(m.installed(&chinese).plugins[0].title, "相册");
    assert_eq!(
        m.installed(&Languages::default()).plugins[0].title,
        "Photos"
    );
    let id = PluginId::parse(&plugin.id).unwrap();
    assert_eq!(
        m.installed_detail(&id, &chinese).unwrap().tags,
        ["相册", "AI"]
    );
    assert_eq!(
        m.installed_detail(&id, &chinese)
            .unwrap()
            .subtitle
            .as_deref(),
        Some("手机相册备份")
    );
    assert_eq!(
        m.installed_detail(&id, &english()).unwrap().tags,
        ["Photos", "AI"]
    );

    let icon = plugin.icon.clone().expect("有图标");
    let sha = sha256_hex(ICON.as_bytes());
    assert_eq!(
        icon.small.path,
        format!("/_wonton/api/images/{sha}/icon-192.png")
    );
    let png = m.icon_png(&sha, Variant::Small).await.unwrap().unwrap();
    assert_eq!(image::load_from_memory(&png).unwrap().width(), 192);
    assert_eq!(m.icon_png(&"0".repeat(64), Variant::Large).await, Ok(None));

    let detail = m
        .judged_detail(&PluginId::parse("app.photos").unwrap(), &english())
        .await
        .unwrap();
    assert_eq!(detail.release_notes.as_deref(), Some("First release"));
    assert_eq!(
        detail.requirements[0].text,
        crate::l10n::text(
            &english(),
            "plugin-install-req-memory-line",
            &[("memory", "2G".into())]
        )
    );
    assert_eq!(detail.author.unwrap().name, "Example");
}
