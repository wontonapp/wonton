//! 接受 Bot 的私聊邀请，加密的路径也走同一段。

use wonton_client::{Action, ChatAccount, RoomMembership};
use wonton_matrix::{MatrixSession, OwnedRoomId, OwnedUserId};

use super::super::support::{Home, OWNER, Phone, WAIT};

/// Bot 建私聊前等主人当前设备的密钥上服务器：Bot 发消息时的收信人设备表来自它本地 crypto store，
/// 手机的密钥还没上服务器它就查不到这台设备，首条消息的房间密钥不会发给手机，消息永远解不开。
/// 以服务器为准（`/keys/query`），没有就等下一次 keys/upload 成功应答后再查。
async fn wait_for_owner_device_keys(home: &Home, phone: &Phone, bot: &MatrixSession) {
    // 先订阅再允许放行；查询前或查询中完成的上传也必须触发下一次查询。
    let mut completed = home.key_uploads_completed();
    home.mark_device_keys_wait_started();
    let device_id = match &phone.chat().account {
        ChatAccount::SignedIn { device_id, .. } => device_id.clone(),
        other => panic!("等设备密钥前应已登录：{other:?}"),
    };
    let owner: OwnedUserId = OWNER.parse().unwrap();
    let waiting = async {
        loop {
            if bot
                .server_device_ids_of(&owner)
                .await
                .expect("查主人的设备")
                .iter()
                .any(|id| id.as_str() == device_id)
            {
                return;
            }
            completed.changed().await.expect("假核心的上传完成通知");
        }
    };
    if tokio::time::timeout(WAIT, waiting).await.is_err() {
        panic!(
            "等主人的设备密钥（{device_id}）上服务器超时：手机的 keys/upload 尚未成功或服务器仍查不到设备（完成计数 {}）",
            *completed.borrow()
        );
    }
}

/// Bot 发来不加密私聊的邀请，等房间名同步成 Bot 的名字、对方也认出来后主人再接受。
pub(crate) async fn accept_the_bots_invite(
    home: &Home,
    phone: &Phone,
    bot: &MatrixSession,
) -> OwnedRoomId {
    accept_the_bots_invite_with(home, phone, bot, false).await
}

/// 同上，但房间加密：已有加密房间的路径（密钥交接、加密媒体）在这里验证。
pub(crate) async fn accept_the_bots_encrypted_invite(
    home: &Home,
    phone: &Phone,
    bot: &MatrixSession,
) -> OwnedRoomId {
    accept_the_bots_invite_with(home, phone, bot, true).await
}

async fn accept_the_bots_invite_with(
    home: &Home,
    phone: &Phone,
    bot: &MatrixSession,
    encrypted: bool,
) -> OwnedRoomId {
    phone.wait_ready().await;
    wait_for_owner_device_keys(home, phone, bot).await;
    let owner: OwnedUserId = OWNER.parse().unwrap();
    let room_id = bot
        .create_direct_chat(&owner, encrypted)
        .await
        .expect("Bot 发起私聊");
    let invite = phone
        .wait_chat("收到 Bot 的邀请", |view| {
            view.rooms
                .iter()
                .find(|row| {
                    row.room_id == room_id.as_str()
                        && row.membership == RoomMembership::Invited
                        && row.is_direct
                        && row.name == "Hermes"
                        && row.direct_user_id.as_deref() == Some(bot.user_id().as_str())
                })
                .cloned()
        })
        .await;
    assert_eq!(invite.name, "Hermes");
    assert_eq!(
        invite.direct_user_id.as_deref(),
        Some(bot.user_id().as_str())
    );
    phone
        .dispatch(Action::Chat {
            action: wonton_protocol::ChatAction::JoinRoom {
                room_id: room_id.to_string(),
            },
        })
        .unwrap();
    let joined = phone
        .wait_chat("加入私聊", |view| {
            view.rooms
                .iter()
                .find(|row| {
                    row.room_id == room_id.as_str()
                        && row.membership == RoomMembership::Joined
                        && row.is_direct
                        && row.direct_user_id.as_deref() == Some(bot.user_id().as_str())
                })
                .cloned()
        })
        .await;
    assert_eq!(joined.is_encrypted, encrypted);
    assert_eq!(
        joined.direct_user_id.as_deref(),
        Some(bot.user_id().as_str())
    );
    room_id
}
