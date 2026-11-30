use std::collections::BTreeSet;

use super::super::fake::start;
use super::super::{Avatar, BotSpec};
use super::common::{connect, members, spec};
use crate::plugin::languages::Languages;

#[tokio::test]
async fn reinstalling_keeps_the_account_and_home_room_unless_the_owner_left_it() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    let taken = BTreeSet::new();
    let first = matrix.provision_bot(&spec("echo", &taken)).await.unwrap();
    matrix
        .hand_over("owner", &first, &Languages::default())
        .await
        .unwrap();
    matrix
        .delete_device(&first.account.user_id, &first.device_id)
        .await
        .unwrap();
    let revoked = !fake.state().tokens.contains_key(&first.access_token);
    assert!(revoked, "吊销设备后令牌立即失效");

    {
        let mut state = fake.state();
        let profile = state.users.get_mut("@echo:test").unwrap();
        profile.display_name = Some("主人改过的名字".into());
        profile.avatar_url = Some("mxc://test/owner-avatar".into());
    }
    let previous = first.account.clone();
    let again = matrix
        .provision_bot(&BotSpec {
            previous: Some(&previous),
            avatar: Some(Avatar {
                content_type: "image/png",
                filename: "replacement.png",
                data: b"replacement",
            }),
            ..spec("echo", &taken)
        })
        .await
        .unwrap();
    assert_eq!(again.account, first.account, "沿用账号和主房间");
    assert_ne!(again.device_id, first.device_id, "每次安装一台新设备");
    assert_eq!(
        fake.state()
            .rooms
            .keys()
            .filter(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
            .count(),
        1
    );
    assert_eq!(
        fake.state().user("@echo:test").display_name.as_deref(),
        Some("主人改过的名字")
    );
    assert_eq!(
        fake.state().user("@echo:test").avatar_url.as_deref(),
        Some("mxc://test/owner-avatar")
    );
    assert_eq!(fake.state().display_name_writes, 1);
    assert!(fake.state().media.is_empty());

    // 主人退出了已经交出去的房间：再装时新建一个，不往主人结束掉的私聊里发。
    {
        let mut state = fake.state();
        let room = state.rooms.get_mut(&first.account.home_room).unwrap();
        room.members.remove("@owner:test");
        room.left.insert("@owner:test".to_owned());
    }
    let third = matrix
        .provision_bot(&BotSpec {
            previous: Some(&previous),
            ..spec("echo", &taken)
        })
        .await
        .unwrap();
    assert_eq!(third.account.user_id, first.account.user_id);
    assert_ne!(third.account.home_room, first.account.home_room);
    assert_eq!(
        fake.state().user("@echo:test").display_name.as_deref(),
        Some("主人改过的名字")
    );
    assert!(
        matrix
            .hand_over("owner", &third, &Languages::default())
            .await
            .unwrap()
    );
    assert_eq!(members(&fake, &third.account.home_room).len(), 2);
}

#[tokio::test]
async fn a_home_room_never_handed_to_the_owner_is_kept_for_the_next_install() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    let taken = BTreeSet::new();
    // 上次安装在交给主人之前就失败了：房间建好了但没写进主人的 m.direct。
    let first = matrix.provision_bot(&spec("echo", &taken)).await.unwrap();
    let previous = first.account.clone();
    let again = matrix
        .provision_bot(&BotSpec {
            previous: Some(&previous),
            ..spec("echo", &taken)
        })
        .await
        .unwrap();
    assert_eq!(again.account, first.account, "重试不另建房间");
    // 交到一半：主人被重新邀请过一次。
    fake.state()
        .rooms
        .get_mut(&first.account.home_room)
        .unwrap()
        .invited
        .insert("@owner:test".to_owned());
    let third = matrix
        .provision_bot(&BotSpec {
            previous: Some(&previous),
            ..spec("echo", &taken)
        })
        .await
        .unwrap();
    assert_eq!(third.account, first.account);
    assert_eq!(
        fake.state()
            .rooms
            .keys()
            .filter(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
            .count(),
        1
    );
    assert!(
        matrix
            .hand_over("owner", &third, &Languages::default())
            .await
            .unwrap()
    );
    assert_eq!(members(&fake, &first.account.home_room).len(), 2);
}

#[tokio::test]
async fn an_abandoned_home_room_is_recovered_without_the_install_record() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    let first = matrix
        .provision_bot(&spec("echo", &BTreeSet::new()))
        .await
        .unwrap();
    // 记录里只留下账号、房间还没写（建房响应丢了）：只能靠建房时写下的标记捡回来。
    let mut previous = first.account.clone();
    previous.home_room.clear();
    let again = matrix
        .provision_bot(&BotSpec {
            previous: Some(&previous),
            ..spec("echo", &BTreeSet::new())
        })
        .await
        .unwrap();
    assert_eq!(again.account, first.account, "捡回上次的房间");
    assert_eq!(
        fake.state()
            .rooms
            .keys()
            .filter(|id| id.as_str() != super::fake::ADMIN_ROOM_ID)
            .count(),
        1
    );
}
