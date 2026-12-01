//! 手机经隧道和本地代理登录主人的 Matrix 账号、和 Bot 聊天，重启后会话和加密都还在；本机聊天存储丢了重新登录成新设备，发送者照样显示名字。

use wonton_client::{Action, RecoveryStatus, TimelineContent};
use wonton_protocol::{TimelineAction, TimelineTarget};

use super::accept_the_bots_invite;
use super::chat_with_the_bot;
use super::read_and_wait_for_recovery;
use super::support::{Home, OWNER, Phone, Timeline};
use super::text;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn the_owner_chats_with_a_bot_through_the_tunnel_and_keeps_it_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    phone.connect(&home);

    // 连上家里的服务器后自动登录：经隧道向核心要登录令牌，用它登录主人的账号。
    let (user_id, device_id) = phone.signed_in().await;
    assert_eq!(user_id, OWNER);
    assert_eq!(home.login_tokens(), 1);

    let bot = home.bot("hermes", "Hermes").await;
    let room_id = accept_the_bots_invite(&home, &phone, &bot).await;
    chat_with_the_bot(&phone, &bot, &room_id).await;
    let recovery_key = read_and_wait_for_recovery(&phone, &room_id).await;
    drop(phone);

    // 重启：用同一个数据目录，恢复上次的会话，不再要登录令牌；加密的历史仍能解密。主人还没确认保存恢复密钥，
    // 所以还能看到它；确认后从 ViewModel 和本机都清掉，再重启也不会出现。
    let phone = Phone::open(dir.path());
    let (_, restored) = phone.signed_in().await;
    assert_eq!(restored, device_id, "重启后应是同一台设备");
    assert_eq!(home.login_tokens(), 1, "恢复会话不应再要登录令牌");
    assert_eq!(phone.chat().encryption.recovery_key, Some(recovery_key));
    let mut timeline = Timeline::open(&phone, room_id.as_str()).await;
    timeline
        .until("重启后仍能解密历史", |item| {
            text(item, "你好，主人")
        })
        .await;
    phone
        .dispatch(Action::Chat {
            action: wonton_protocol::ChatAction::ConfirmRecoveryKeySaved,
        })
        .unwrap();
    assert_eq!(phone.chat().encryption.recovery_key, None);
    drop(timeline);
    drop(phone);

    let phone = Phone::open(dir.path());
    phone.signed_in().await;
    let encryption = phone
        .wait_chat("重启后恢复仍是开启的", |view| {
            (view.encryption.recovery == RecoveryStatus::Enabled).then(|| view.encryption.clone())
        })
        .await;
    assert_eq!(
        encryption.recovery_key, None,
        "确认保存后不应再显示恢复密钥"
    );
    drop(phone);

    // 本机的聊天存储丢了（比如只恢复了一部分 App 数据）：登录状态单独留着也不能用，重新要令牌登录成一台新设备，
    // 不拿旧的设备 ID 配一套新的设备密钥。
    std::fs::remove_dir_all(dir.path().join("servers/1/matrix/store")).expect("删掉聊天存储");
    let phone = Phone::open(dir.path());
    let (_, fresh) = phone.signed_in().await;
    assert_ne!(fresh, device_id, "存储丢了应登录成新设备");
    assert_eq!(home.login_tokens(), 2, "存储丢了应重新要登录令牌");

    // 新设备的发送者照样显示名字：同步只带了最新一条的发送者，其余的成员资料在打开房间后从服务器补上。
    phone
        .wait_chat("新设备同步到私聊", |view| {
            view.rooms
                .iter()
                .any(|row| row.room_id == room_id.as_str())
                .then_some(())
        })
        .await;
    let mut timeline = Timeline::open(&phone, room_id.as_str()).await;
    // 新设备上只同步到了最新一条，像界面那样向前翻一页。
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::PaginateBackwards {
                target: TimelineTarget {
                    room_id: room_id.to_string(),
                    thread_root: None,
                },
            },
        })
        .unwrap();
    timeline
        .until(
            "新设备上 Bot 的消息显示 Bot 的名字",
            |item| match &item.content {
                TimelineContent::Message { message }
                    if message.sender_id == bot.user_id().as_str()
                        && message.sender_name == "Hermes" =>
                {
                    Some(())
                }
                _ => None,
            },
        )
        .await;
}
