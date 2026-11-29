//! 换提供方版本时按必需能力放行或拦截：最后一家提供方丢了能力就拦，留着能力或还有别家就放行。

use super::*;

#[tokio::test]
async fn upgrading_the_last_required_provider_without_its_capability_is_blocked_without_writes() {
    let (github, docker, m, _dir) = with_github(false).await;
    release(&github, &provider("1.0.0", true));
    install(&m, SOURCE).await;
    m.install(
        &consumer("  requires: [x-acme.search]\n"),
        &[],
        super::super::langs(),
    )
    .await
    .unwrap();
    release(&github, &provider("1.1.0", false));
    let before = docker.writes();
    let preview = m
        .preview_upgrade(&id(), UpgradeTo::Offered, None, &zh())
        .await
        .unwrap();
    assert_eq!(
        preview.blocked_category,
        Some(BlockedCategory::CapabilityDropped)
    );
    assert!(preview.blocked.is_some());
    assert_eq!(docker.writes(), before);
    let package = PluginPackage::parse(&provider("1.1.0", false), &zh()).unwrap();
    let error = m
        .upgrade_upload(
            &id(),
            package,
            vec![],
            vec![],
            false,
            &[],
            &Default::default(),
            &zh(),
        )
        .await
        .unwrap_err();
    match error {
        InstallError::InUse { plugins, .. } => {
            assert_eq!(plugins.len(), 1);
            assert_eq!(plugins[0].id, consumer_id().to_string());
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(version(&m), "1.0.0");
    assert_eq!(docker.writes(), before);
    assert_eq!(image(&docker, &web()), "web:1.0.0");
}

#[tokio::test]
async fn upgrading_a_provider_retaining_its_required_capability_keeps_the_consumer_connected() {
    let (github, docker, m, _dir) = with_github(false).await;
    release(&github, &provider("1.0.0", true));
    install(&m, SOURCE).await;
    m.install(
        &consumer("  requires: [x-acme.search]\n"),
        &[],
        super::super::langs(),
    )
    .await
    .unwrap();
    release(&github, &provider("1.1.0", true));
    upgrade(&m).await.unwrap();
    assert_eq!(version(&m), "1.1.0");
    assert_eq!(image(&docker, &web()), "web:1.1.0");
    let route = m
        .capability_route(&consumer_id(), "x-acme.search", &zh(), None)
        .await
        .ok()
        .unwrap();
    assert_eq!(route.provider, id());
}

#[tokio::test]
async fn upgrading_a_provider_can_drop_a_capability_when_an_alternative_remains() {
    let (github, _docker, m, _dir) = with_github(false).await;
    release(&github, &provider("1.0.0", true));
    install(&m, SOURCE).await;
    let alternative = provider("1.0.0", true).replace("id: app.hello", "id: app.alternative");
    m.install(&alternative, &[], super::super::langs())
        .await
        .unwrap();
    m.install(
        &consumer("  requires: [x-acme.search]\n"),
        &[],
        super::super::langs(),
    )
    .await
    .unwrap();
    release(&github, &provider("1.1.0", false));
    let preview = m
        .preview_upgrade(&id(), UpgradeTo::Offered, None, &zh())
        .await
        .unwrap();
    assert!(preview.blocked_category.is_none());
    upgrade(&m).await.unwrap();
    assert_eq!(version(&m), "1.1.0");
    let route = m
        .capability_route(&consumer_id(), "x-acme.search", &zh(), None)
        .await
        .ok()
        .unwrap();
    assert_eq!(route.provider, PluginId::parse("app.alternative").unwrap());
}
