use serde_json::json;

use super::super::fake::start;
use super::common::connect;

#[tokio::test]
async fn a_direct_room_is_created_without_encryption() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    let owner = matrix.login("owner", "手机").await.unwrap();
    let room = matrix
        .session(&owner)
        .create_direct_room("@echo:test")
        .await
        .unwrap();
    let state = fake.state();
    assert!(!state.rooms[&room].encrypted, "私聊不加密");
    assert!(
        !state.room_state[&room]
            .events
            .contains_key(&("m.room.encryption".to_owned(), String::new())),
        "私聊没有 m.room.encryption"
    );
    assert_eq!(
        state.room_state[&room].events[&("m.room.power_levels".to_owned(), String::new())]["users"]
            ["@echo:test"],
        100,
        "对方仍是高权限"
    );
}

#[tokio::test]
async fn a_bot_contact_room_is_created_without_encryption() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    let bot = matrix.login("hermes", "Wonton contacts").await.unwrap();
    let room = matrix
        .session(&bot)
        .invite_as_contact("@owner:test")
        .await
        .unwrap();
    let state = fake.state();
    assert!(!state.rooms[&room].encrypted, "联系人私聊不加密");
    assert!(
        !state.room_state[&room]
            .events
            .contains_key(&("m.room.encryption".to_owned(), String::new())),
        "联系人私聊没有 m.room.encryption"
    );
    assert!(state.rooms[&room].invited.contains("@owner:test"));
    assert_eq!(
        state.user("@hermes:test").direct,
        Some(json!({"@owner:test": [&room]}))
    );
}
