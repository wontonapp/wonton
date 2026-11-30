use std::collections::BTreeSet;

use super::super::fake::start;
use super::super::{BotAccount, BotSpec, MatrixError};
use super::common::{connect, members, spec};

#[tokio::test]
async fn a_bot_that_cannot_get_its_home_room_leaves_no_device_behind() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    fake.state().refuse_rooms = true;
    let taken = BTreeSet::new();
    let err = matrix
        .provision_bot(&spec("echo", &taken))
        .await
        .unwrap_err();
    assert_eq!(err.errcode(), "M_UNKNOWN", "{err}");
    assert!(
        fake.state().devices("@echo:test").is_empty(),
        "没建好的 Bot 设备要吊销"
    );
}

#[tokio::test]
async fn a_failed_invite_leaves_the_owner_out_of_the_room() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    fake.state().refuse_invites = true;
    let taken = BTreeSet::new();
    let err = matrix
        .provision_bot(&spec("echo", &taken))
        .await
        .unwrap_err();
    assert_eq!(err.errcode(), "M_UNKNOWN", "{err}");
    let first_room = fake
        .state()
        .rooms
        .keys()
        .find(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
        .unwrap()
        .clone();
    {
        let state = fake.state();
        assert_eq!(
            state
                .rooms
                .keys()
                .filter(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
                .count(),
            1
        );
        let room = &state.rooms[&first_room];
        assert!(
            !room.members.contains("@owner:test"),
            "建房成功后失败，主人要退出，房间不留在他列表里"
        );
        assert!(room.left.contains("@owner:test"), "主人是以退出结束的");
        assert_eq!(state.user("@owner:test").direct, None);
        assert!(state.devices("@echo:test").is_empty());
    }
    // 邀请恢复后重装：另建一间，旧的那间已经没人再看一眼。
    fake.state().refuse_invites = false;
    let again = matrix.provision_bot(&spec("echo", &taken)).await.unwrap();
    assert_eq!(again.account.user_id, "@echo-2:test");
    // 旧房间还留在服务器上，但主人已经退出、不在他的列表里。
    assert_ne!(again.account.home_room, first_room);
    assert!(!members(&fake, &first_room).contains("@owner:test"));
    assert_eq!(
        fake.state()
            .rooms
            .keys()
            .filter(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
            .count(),
        2
    );
}

#[tokio::test]
async fn a_failed_join_leaves_the_owner_out_of_the_room() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    fake.state().refuse_joins = true;
    let taken = BTreeSet::new();
    let err = matrix
        .provision_bot(&spec("echo", &taken))
        .await
        .unwrap_err();
    assert_eq!(err.errcode(), "M_UNKNOWN", "{err}");
    let first_room = fake
        .state()
        .rooms
        .keys()
        .find(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
        .unwrap()
        .clone();
    {
        let state = fake.state();
        let room = &state.rooms[&first_room];
        assert!(
            !room.members.contains("@owner:test"),
            "Bot 进来失败时主人也要退出，房间不留在他列表里"
        );
        assert!(room.left.contains("@owner:test"), "主人是以退出结束的");
        assert!(
            room.invited.contains("@echo:test"),
            "邀请已经发出去了，留在旧房间上"
        );
        assert_eq!(state.user("@owner:test").direct, None);
        assert!(state.devices("@echo:test").is_empty());
    }
    // 加入恢复后重装：同一个账号，另建一间；旧房间上的邀请留着，主人也看不到它。
    fake.state().refuse_joins = false;
    let previous = BotAccount {
        user_id: "@echo:test".into(),
        home_room: String::new(),
    };
    let again = matrix
        .provision_bot(&BotSpec {
            previous: Some(&previous),
            ..spec("echo", &taken)
        })
        .await
        .unwrap();
    assert_eq!(again.account.user_id, "@echo:test");
    assert_ne!(again.account.home_room, first_room);
    assert!(!members(&fake, &first_room).contains("@owner:test"));
    assert_eq!(
        fake.state()
            .rooms
            .keys()
            .filter(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
            .count(),
        2
    );
}

#[tokio::test]
async fn a_lost_create_room_response_leaves_no_room_for_the_owner() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    // 服务端会建好房间，但客户端拿不到响应：room_id 丢了，原来的清理块碰不到这间房。
    fake.state().drop_next_room_create = true;
    let taken = BTreeSet::new();
    let err = matrix
        .provision_bot(&spec("echo", &taken))
        .await
        .unwrap_err();
    assert!(matches!(err, MatrixError::Unavailable { .. }), "{err}");
    let first_room = fake
        .state()
        .rooms
        .keys()
        .find(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
        .unwrap()
        .clone();
    {
        let state = fake.state();
        assert_eq!(
            state
                .rooms
                .keys()
                .filter(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
                .count(),
            1
        );
        let room = &state.rooms[&first_room];
        assert!(
            !room.members.contains("@owner:test"),
            "响应丢了、主人却是成员时要按标记退出"
        );
        assert!(room.left.contains("@owner:test"), "主人是以退出结束的");
        assert!(state.devices("@echo:test").is_empty());
    }
    // 重试另建一间，旧的那间主人已经退出、不在列表里。
    let again = matrix.provision_bot(&spec("echo", &taken)).await.unwrap();
    assert_ne!(again.account.home_room, first_room);
    assert!(!members(&fake, &first_room).contains("@owner:test"));
    assert_eq!(
        fake.state()
            .rooms
            .keys()
            .filter(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
            .count(),
        2
    );
}
