//! 权限预览的说明用 ADR 的通知，中英文都按请求语言给。

use super::super::super::fake_docker::FakeDocker;
use super::super::super::languages::Languages;
use super::super::super::package::PluginPackage;
use super::super::manager::manager_with;
use super::super::package;

#[tokio::test]
async fn privilege_previews_use_adr_notices_in_both_languages() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    let host = package(
        "  web:\n    image: nginx\n    network_mode: host\n    healthcheck: {test: ['CMD', 'true']}\n",
        "  permissions: [network.host]",
    );
    let host = PluginPackage::parse(&host, &super::langs()).unwrap();
    let zh = m
        .preview_install(&host, &Languages::from_header(Some("zh")))
        .await
        .unwrap();
    let zh_notice = zh
        .permissions
        .iter()
        .find(|line| line.permission == "network.host")
        .and_then(|line| line.notice.as_deref());
    // 期望值用目录本身格式化出来。
    assert_eq!(
        zh_notice,
        Some(
            crate::l10n::text(
                &Languages::from_header(Some("zh")),
                "permission-notice-network-host",
                &[]
            )
            .as_str()
        )
    );

    let en = m
        .preview_install(&host, &Languages::from_header(Some("en-US")))
        .await
        .unwrap();
    let en_notice = en
        .permissions
        .iter()
        .find(|line| line.permission == "network.host")
        .and_then(|line| line.notice.as_deref());
    assert_eq!(
        en_notice,
        Some(
            crate::l10n::text(
                &Languages::from_header(Some("en-US")),
                "permission-notice-network-host",
                &[]
            )
            .as_str()
        )
    );

    let socket = package(
        "  web:\n    image: nginx\n    volumes: ['/var/run/docker.sock:/var/run/docker.sock']",
        "  permissions: [docker.socket]",
    );
    let socket = PluginPackage::parse(&socket, &super::langs()).unwrap();
    let highest = m
        .preview_install(&socket, &Languages::from_header(Some("en-US")))
        .await
        .unwrap();
    let highest_notice = highest
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .and_then(|line| line.notice.as_deref());
    assert_eq!(
        highest_notice,
        Some(
            crate::l10n::text(
                &Languages::from_header(Some("en-US")),
                "permission-notice-highest-risk",
                &[]
            )
            .as_str()
        )
    );
}
