//! 安装预览：摘要、信任级别、镜像未固定和内存要求的提示、已装过的拦截，图标在装前可取。

use wonton_protocol::PluginTrust;

use super::super::super::fake_docker::FakeDocker;
use super::super::super::gallery::Variant;
use super::super::super::package::PluginPackage;
use super::super::super::package_files::sha256_hex;
use super::super::manager::manager_with;
use super::super::package;
use super::common::*;

#[tokio::test]
async fn previews_explain_what_will_be_installed_or_why_not() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    let preview = m.preview_install(&photos(ICON), &english()).await.unwrap();
    assert_eq!(preview.digest, photos(ICON).digest());
    assert_eq!(preview.trust, PluginTrust::Local);
    assert_eq!(preview.blocked, None);
    let notices: Vec<&str> = preview.notices.iter().map(|n| n.text.as_str()).collect();
    // 期望值用目录本身格式化出来（en-US 回落到 en）。
    let unpinned = crate::l10n::text(
        &english(),
        "install-images-unpinned",
        &[(
            "images",
            crate::l10n::text(
                &english(),
                "install-image",
                &[("service", "web".into()), ("image", "nginx:1.27".into())],
            )
            .into(),
        )],
    );
    assert!(notices.contains(&unpinned.as_str()), "{notices:?}");
    assert!(
        notices.contains(
            &crate::l10n::text(
                &english(),
                "plugin-install-req-memory-line",
                &[("memory", "2G".into())]
            )
            .as_str()
        ),
        "{notices:?}"
    );
    // 确认页显示的图标在装之前就取得到。
    let sha = sha256_hex(ICON.as_bytes());
    assert!(m.icon_png(&sha, Variant::Large).await.unwrap().is_some());

    m.install_package(photos(ICON), &[], super::langs())
        .await
        .unwrap();
    let again = m.preview_install(&photos(ICON), &english()).await.unwrap();
    // 期望值用目录本身格式化出来；装的就是同一种包，版本一样。
    let installed = photos(ICON);
    let expected = crate::l10n::text(
        &english(),
        "install-already-installed",
        &[
            ("id", installed.manifest.id.to_string().into()),
            ("version", installed.manifest.version.as_str().into()),
        ],
    );
    assert_eq!(again.blocked.unwrap(), expected);

    let host = package(
        "  web:\n    image: nginx\n    network_mode: host\n    healthcheck: {test: ['CMD', 'true']}\n",
        "  permissions: [network.host]",
    );
    let host = PluginPackage::parse(&host, &super::langs()).unwrap();
    let preview = m.preview_install(&host, &english()).await.unwrap();
    assert_eq!(preview.blocked, None);
    assert_eq!(
        preview.permissions[0].risk,
        Some(wonton_protocol::PermissionRisk::VeryHigh)
    );
    assert!(preview.permissions[0].supported);
}
