use std::collections::BTreeSet;

use serde_json::json;

use super::super::fake::start;
use super::super::{Avatar, BotSpec};
use super::common::{connect, spec};
use crate::plugin::languages::Languages;

#[tokio::test]
async fn a_bot_gets_an_account_a_device_and_a_room_it_hands_to_the_owner_later() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    let taken = BTreeSet::new();
    let avatar = Avatar {
        content_type: "image/png",
        filename: "avatar.png",
        data: b"png",
    };
    let bot = matrix
        .provision_bot(&BotSpec {
            avatar: Some(avatar),
            ..spec("echo", &taken)
        })
        .await
        .unwrap();
    assert_eq!(bot.account.user_id, "@echo:test");
    assert_eq!(bot.owner, "@owner:test");
    // 带令牌的结构打印出来不含令牌。
    assert!(!format!("{bot:?}").contains(&bot.access_token));
    let login = matrix.login("echo", "测试").await.unwrap();
    assert!(!format!("{login:?}").contains(&login.access_token));
    let home = bot.account.home_room.clone();
    {
        let state = fake.state();
        let device = ("@echo:test".to_owned(), bot.device_id.clone());
        assert_eq!(state.tokens[&bot.access_token], device);
        let profile = state.user("@echo:test");
        assert_eq!(profile.display_name.as_deref(), Some("回声"));
        assert_eq!(state.media, [("image/png".to_owned(), b"png".to_vec())]);
        assert!(
            profile
                .avatar_url
                .as_deref()
                .is_some_and(|u| u.starts_with("mxc://"))
        );
        // 主房间：主人建的不加密房间，主人邀请、Bot 接受之后主人退出。房间列表只要没退出的房间，交付（写
        // m.direct）之前这条私聊就不在主人的列表里。
        let room = &state.rooms[&home];
        assert!(!room.encrypted, "主房间不加密");
        assert!(
            !state.room_state[&home]
                .events
                .contains_key(&("m.room.encryption".to_owned(), String::new())),
            "主房间没有 m.room.encryption"
        );
        assert_eq!(room.members, BTreeSet::from(["@echo:test".to_owned()]));
        assert!(room.left.contains("@owner:test"), "主人建完就退出了");
        assert!(room.invited.is_empty(), "邀请已经被 Bot 接受");
        assert_eq!(state.room_state[&home].creator, "@owner:test");
        assert_eq!(profile.direct, None);
        assert_eq!(state.user("@owner:test").direct, None);
        // 建房间用的主人设备已经退出。
        assert!(state.devices("@owner:test").is_empty());
    }

    // 插件装好后交给主人：主人在里面，双方的 m.direct 都记着它。
    assert!(
        matrix
            .hand_over("owner", &bot, &Languages::default())
            .await
            .unwrap()
    );
    {
        let state = fake.state();
        let both = BTreeSet::from(["@echo:test".to_owned(), "@owner:test".to_owned()]);
        assert_eq!(state.rooms[&home].members, both);
        let owner = state.user("@owner:test");
        assert_eq!(owner.direct, Some(json!({"@echo:test": [&home]})));
        let bot_direct = &state.user("@echo:test").direct;
        assert_eq!(*bot_direct, Some(json!({"@owner:test": [&home]})));
        // 核心代主人临时登录的设备已经退出。
        assert!(state.devices("@owner:test").is_empty());
    }
    // 主人已经在里面（重装）：不再交一次。
    assert!(
        !matrix
            .hand_over("owner", &bot, &Languages::default())
            .await
            .unwrap()
    );
}
