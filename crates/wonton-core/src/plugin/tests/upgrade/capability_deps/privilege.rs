//! 新版本用别家才能提供的高权限能力顶替原来的：主人没确认过连接就拦，确认过就沿用。

use super::*;

#[tokio::test]
async fn provider_upgrade_cannot_grant_an_unconfirmed_high_privilege_replacement() {
    let (github, docker, m, _dir) = with_github(false).await;
    let original = provider("1.0.0", true)
        .replace("x-acme.search:", "x-acme.agent:")
        .replace("  permissions: []", "  permissions: [docker.socket]")
        .replace(
            "    volumes: ['data:/data']",
            "    volumes: ['data:/data', '/var/run/docker.sock:/var/run/docker.sock']",
        );
    release(&github, &original);
    install(&m, SOURCE).await;
    let alternative = original.replace("id: app.hello", "id: app.alternative");
    m.install(
        &alternative,
        &permissions(&alternative),
        super::super::langs(),
    )
    .await
    .unwrap();
    m.install(
        &consumer("  requires: [x-acme.agent]\n")
            .replace("WONTON_X_ACME_SEARCH_URL", "WONTON_X_ACME_AGENT_URL"),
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
    let error = upgrade(&m).await.unwrap_err();
    assert_eq!(error.kind(), "in_use");
    assert_eq!(version(&m), "1.0.0");
    assert_eq!(docker.writes(), before);
    assert_eq!(
        m.capability_route(&consumer_id(), "x-acme.agent", &zh(), None)
            .await
            .unwrap()
            .provider,
        id()
    );
}

#[tokio::test]
async fn provider_upgrade_reuses_a_previously_confirmed_high_privilege_connection() {
    let (github, _docker, m, _dir) = with_github(false).await;
    let original = provider("1.0.0", true)
        .replace("x-acme.search:", "x-acme.agent:")
        .replace("  permissions: []", "  permissions: [docker.socket]")
        .replace(
            "    volumes: ['data:/data']",
            "    volumes: ['data:/data', '/var/run/docker.sock:/var/run/docker.sock']",
        );
    release(&github, &original);
    install(&m, SOURCE).await;
    let alternative = original.replace("id: app.hello", "id: app.alternative");
    m.install(
        &alternative,
        &permissions(&alternative),
        super::super::langs(),
    )
    .await
    .unwrap();
    m.install(
        &consumer("  requires: [x-acme.agent]\n")
            .replace("WONTON_X_ACME_SEARCH_URL", "WONTON_X_ACME_AGENT_URL"),
        &[],
        super::super::langs(),
    )
    .await
    .unwrap();
    for selected in ["app.alternative", "app.hello"] {
        m.set_consumer_capability(
            &consumer_id(),
            wonton_protocol::ConsumerCapabilityChoice {
                capability: "x-acme.agent".into(),
                provider: Some(selected.into()),
            },
            &zh(),
        )
        .await
        .unwrap();
    }
    release(&github, &provider("1.1.0", false));
    upgrade(&m).await.unwrap();
    assert_eq!(version(&m), "1.1.0");
    assert_eq!(
        m.capability_route(&consumer_id(), "x-acme.agent", &zh(), None)
            .await
            .unwrap()
            .provider,
        PluginId::parse("app.alternative").unwrap()
    );
}
