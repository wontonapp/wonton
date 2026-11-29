//! 主人明确选过这家提供方：连接行不在或带着 problem 时仍列出来能补，明显选过别家则不列。

use super::*;

/// 默认是别家、主人明确把使用方选到 hello：hello 的连接行不在或带着 problem 时，它的升级页仍列这个使用方。
async fn hello_explicitly_selected() -> (
    FakeGitHub,
    FakeDocker,
    Arc<PluginManager>,
    tempfile::TempDir,
) {
    let (github, docker, m, dir) = with_github(false).await;
    let alternative = agent_provider("1.0.0", true).replace("id: app.hello", "id: app.alternative");
    m.install(
        &alternative,
        &permissions(&alternative),
        super::super::langs(),
    )
    .await
    .unwrap();
    release(&github, &agent_provider("1.0.0", true));
    install(&m, SOURCE).await;
    m.install(&wants_agent(), &[], super::super::langs())
        .await
        .unwrap();
    m.set_consumer_capability(
        &consumer_id(),
        wonton_protocol::ConsumerCapabilityChoice {
            capability: "x-acme.agent".into(),
            provider: Some(id().to_string()),
        },
        &zh(),
    )
    .await
    .unwrap();
    let consumer = consumer_id().to_string();
    assert_eq!(
        m.selected_provider_for_test(&consumer, "x-acme.agent"),
        Some(id().to_string())
    );
    (github, docker, m, dir)
}

/// 明确选过这家、连接行却根本没写进去（目标 Bot 不可用或手改记录）：页面仍列出来，能补。
#[tokio::test]
async fn a_provider_explicitly_selected_without_a_connection_is_still_offered() {
    let (github, _docker, m, _dir) = hello_explicitly_selected().await;
    let consumer = consumer_id().to_string();
    m.forget_connection_for_test(&consumer);
    release(&github, &agent_provider("1.1.0", true));
    let preview = m
        .preview_upgrade(&id(), UpgradeTo::Offered, None, &zh())
        .await
        .unwrap();
    assert!(
        preview
            .wanting_plugins
            .iter()
            .any(|plugin| plugin.id == consumer)
    );
}

/// 明确选过这家、连接行还在但带着 problem（提供方停着、重选那次失败）：也列，能在升级页重试；
/// 这种行 `ready` 是 true，只靠 `problem` 认出来。
#[tokio::test]
async fn a_provider_explicitly_selected_with_a_broken_connection_is_still_offered() {
    let (github, _docker, m, _dir) = hello_explicitly_selected().await;
    let consumer = consumer_id().to_string();
    m.mark_connection_broken_for_test(&consumer, &id().to_string(), "x-acme.agent");
    release(&github, &agent_provider("1.1.0", true));
    let preview = m
        .preview_upgrade(&id(), UpgradeTo::Offered, None, &zh())
        .await
        .unwrap();
    assert!(
        preview
            .wanting_plugins
            .iter()
            .any(|plugin| plugin.id == consumer)
    );
}

/// 明确选过别家：这家再提供也不列，免得把已经指向别家的应用误接过来。
#[tokio::test]
async fn a_provider_explicitly_passed_over_is_not_offered() {
    let (github, _docker, m, _dir) = with_github(false).await;
    release(&github, &agent_provider("1.0.0", true));
    install(&m, SOURCE).await;
    let alternative = agent_provider("1.0.0", true).replace("id: app.hello", "id: app.alternative");
    m.install(
        &alternative,
        &permissions(&alternative),
        super::super::langs(),
    )
    .await
    .unwrap();
    m.install(&wants_agent(), &[], super::super::langs())
        .await
        .unwrap();
    m.set_consumer_capability(
        &consumer_id(),
        wonton_protocol::ConsumerCapabilityChoice {
            capability: "x-acme.agent".into(),
            provider: Some("app.alternative".into()),
        },
        &zh(),
    )
    .await
    .unwrap();
    let consumer = consumer_id().to_string();
    assert_eq!(
        m.selected_provider_for_test(&consumer, "x-acme.agent"),
        Some("app.alternative".to_string())
    );
    m.forget_connection_for_test(&consumer);
    release(&github, &agent_provider("1.1.0", true));
    let preview = m
        .preview_upgrade(&id(), UpgradeTo::Offered, None, &zh())
        .await
        .unwrap();
    assert!(
        !preview
            .wanting_plugins
            .iter()
            .any(|plugin| plugin.id == consumer)
    );
}
