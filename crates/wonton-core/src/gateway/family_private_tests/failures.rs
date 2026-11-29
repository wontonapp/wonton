//! 批准失败的各类原因各自报出来，失败的东西不对外发布，重试从记下的进度接着做。

use std::fs;

use hyper::StatusCode;
use wonton_protocol::MemberStatus;

use super::common::*;
use crate::plugin::PluginId;

#[tokio::test]
async fn directory_failure_is_visible_and_retry_resumes_the_saved_approval() {
    let bed = Bed::start().await;
    fs::write(bed.home("alice"), b"not a directory").unwrap();
    let (id, _) = bed.pending("alice", false);
    let reply = bed.approve(&id).await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    assert_eq!(reply.error_kind(), Some("storage"));
    assert_eq!(
        bed.gateway.members.get("alice").unwrap().status,
        MemberStatus::Joined
    );
    fs::remove_file(bed.home("alice")).unwrap();
    let reply = bed.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    assert!(bed.home("alice").is_dir());
    assert!(
        bed.gateway
            .members
            .get("alice")
            .unwrap()
            .private_bot
            .is_none()
    );
}

#[tokio::test]
async fn failed_bot_start_is_not_published_and_retry_reuses_its_reserved_identity() {
    let bed = Bed::start().await;
    let (id, _) = bed.pending("alice", true);
    bed.docker.fail_starts(Some("deliberate start failure"));
    let reply = bed.approve(&id).await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    assert!(
        bed.gateway
            .members
            .get("alice")
            .unwrap()
            .private_bot
            .is_none()
    );
    let reserved = bed.gateway.members.lifecycle("alice").bot.unwrap();
    let account = bed
        .gateway
        .plugins
        .bot_account(&PluginId::parse(AGENT).unwrap(), &reserved.bot)
        .unwrap();
    bed.docker.fail_starts(None);
    let reply = bed.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    assert_eq!(bed.bot("alice"), reserved);
    let recovered = bed
        .gateway
        .plugins
        .bot_account(&PluginId::parse(AGENT).unwrap(), &reserved.bot)
        .unwrap();
    assert_eq!(recovered.user_id, account.user_id);
    assert_eq!(bed.fake.state().devices(&recovered.user_id).len(), 1);
}

#[tokio::test]
async fn missing_default_bot_plugin_is_reported_without_guessing_an_installed_agent() {
    let bed = Bed::start().await;
    bed.gateway.plugins.set_default_bot_plugin(None);
    let (id, _) = bed.pending("alice", true);
    let reply = bed.approve(&id).await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    assert_eq!(reply.error_kind(), Some("not_installed"));
    assert!(
        bed.gateway
            .members
            .get("alice")
            .unwrap()
            .private_bot
            .is_none()
    );
    assert!(bed.gateway.members.lifecycle("alice").bot.is_none());
    bed.gateway
        .plugins
        .set_default_bot_plugin(Some(PluginId::parse(AGENT).unwrap()));
    let reply = bed.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    assert_eq!(bed.bot("alice").plugin_id, AGENT);
}
