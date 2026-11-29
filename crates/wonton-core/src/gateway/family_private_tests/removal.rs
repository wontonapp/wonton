//! 移除成员：家目录和 Bot 数据各自选留，失败时记下选择、重启后按记录的重做。

use std::fs;

use hyper::{Method, StatusCode};
use serde_json::json;

use super::common::*;

#[tokio::test]
async fn removal_respects_independent_home_and_bot_data_choices() {
    let bed = Bed::start().await;
    for (username, delete_home, keep_bot_data) in [("alice", false, true), ("bob", true, false)] {
        let (id, _) = bed.pending(username, true);
        let reply = bed.approve(&id).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
        let bot = bed.bot(username);
        let data = bed.dir.path().join("apps/app-echo/bots").join(&bot.bot);
        fs::write(data.join("memory"), b"private bot data").unwrap();
        fs::write(bed.home(username).join("file"), b"private file").unwrap();
        let reply = bed
            .call(
                Method::POST,
                &wonton_protocol::member_removal_path(username),
                json!({"delete_home": delete_home, "keep_bot_data": keep_bot_data}),
            )
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
        assert_eq!(bed.home(username).exists(), !delete_home);
        assert_eq!(data.join("memory").exists(), keep_bot_data);
        assert!(
            bed.gateway
                .members
                .get(username)
                .unwrap()
                .private_bot
                .is_none()
        );
        assert!(
            bed.fake
                .state()
                .user(&format!("@{username}:test"))
                .deactivated
        );
    }
}

#[tokio::test]
async fn failed_removal_survives_restart_and_uses_the_recorded_choices() {
    let mut bed = Bed::start().await;
    let (id, _) = bed.pending("alice", true);
    let reply = bed.approve(&id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    let home = bed.home("alice");
    let saved = bed.dir.path().join("saved-home");
    fs::rename(&home, &saved).unwrap();
    std::os::unix::fs::symlink(&saved, &home).unwrap();
    let reply = bed
        .call(
            Method::POST,
            &wonton_protocol::member_removal_path("alice"),
            json!({"delete_home": true, "keep_bot_data": true}),
        )
        .await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    fs::remove_file(&home).unwrap();
    fs::rename(&saved, &home).unwrap();
    bed.reopen().await;
    bed.gateway.sync_members().await.unwrap();
    assert!(!home.exists());
    assert!(bed.gateway.members.lifecycle("alice").removal.is_none());
    assert!(
        bed.gateway
            .members
            .get("alice")
            .unwrap()
            .private_bot
            .is_none()
    );
}
