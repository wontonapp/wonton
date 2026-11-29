//! 批准加入建好私人 Bot 与其家目录，对外只给管理元数据。

use std::fs;
use std::os::unix::fs::PermissionsExt;

use hyper::{Method, StatusCode};
use serde_json::{Value, json};
use wonton_protocol::BotKeeper;

use super::common::*;
use crate::plugin::PluginId;
use crate::plugin::bots::BotStore;

#[tokio::test]
async fn approval_builds_private_bot_home_and_exposes_only_management_metadata() {
    let bed = Bed::start().await;
    let (id, device) = bed.pending("alice_smith", true);
    assert!(!bed.home("alice_smith").exists());
    let reply = bed.approve(&id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    assert_eq!(
        bed.gateway
            .tunnel
            .devices
            .get(&device)
            .unwrap()
            .user
            .as_deref(),
        Some("alice_smith")
    );
    let bot = bed.bot("alice_smith");
    let stored = BotStore::new(bed.dir.path().join("plugins/bots"))
        .load(&PluginId::parse(AGENT).unwrap())
        .unwrap();
    let entry = &stored.bots[&bot.bot];
    assert_eq!(
        entry.keeper,
        BotKeeper::User {
            username: "alice_smith".into()
        }
    );
    assert_eq!(
        fs::metadata(bed.home("alice_smith"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    {
        let state = bed.fake.state();
        let room = &state.rooms[&entry.account.home_room];
        assert!(room.members.contains("@alice_smith:test"));
        assert!(!room.members.contains("@owner:test"));
    }
    let reply = bed
        .call(Method::GET, wonton_protocol::MEMBERS_PATH, Value::Null)
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["members"][0]["private_bot"], json!(bot));
    let writes = bed.docker.writes();
    let reply = bed.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    assert_eq!(bed.bot("alice_smith"), bot);
    assert_eq!(
        bed.docker.writes(),
        writes,
        "a completed setup must not restart healthy bots"
    );
}
