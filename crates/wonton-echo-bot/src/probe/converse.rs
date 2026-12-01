//! 收发的主循环：进房间、建好加密、挂上收 Bot 回复的处理，然后一轮轮发。

use std::sync::{Arc, Mutex};

use anyhow::{Context, bail};
use matrix_sdk::config::SyncSettings;
use matrix_sdk::deserialized_responses::EncryptionInfo;
use matrix_sdk::room::Room;
use matrix_sdk::ruma::api::client::keys::get_keys;
use matrix_sdk::ruma::events::room::message::{
    MessageType, OriginalSyncRoomMessageEvent, Relation,
};
use matrix_sdk::ruma::{OwnedEventId, OwnedUserId};
use matrix_sdk::{Client, RoomState};
use tokio::sync::mpsc;

use super::rounds::send_round;
use super::{Message, Options};

/// 按顺序发每条消息，每发一条等 Bot 回一条。
pub(super) async fn converse(client: &Client, options: &Options) -> anyhow::Result<()> {
    let first = client
        .sync_once(SyncSettings::default())
        .await
        .context("首次同步")?;
    let room = client
        .get_room(&options.room)
        .filter(|room| room.state() == RoomState::Joined)
        .with_context(|| format!("主人不在房间 {} 里", options.room))?;
    let encrypted_room = room.latest_encryption_state().await?.is_encrypted();
    // 加密房间：新设备的密钥要真的上服务器，对方才收得到这台设备的消息。先等这个设备的密钥传完，再问一次对方的设备表。
    if encrypted_room {
        client
            .encryption()
            .wait_for_e2ee_initialization_tasks()
            .await;
        ensure_recipient_devices(client, &options.bot).await?;
    }
    let (sender, mut replies) = mpsc::unbounded_channel::<Message>();
    let (room_id, bot) = (options.room.clone(), options.bot.clone());
    let thread = Arc::new(Mutex::new(thread_root(options)?));
    let filter_thread = thread.clone();
    client.add_event_handler(
        move |event: OriginalSyncRoomMessageEvent,
              room: Room,
              encryption: Option<EncryptionInfo>| {
            let sender = sender.clone();
            let root = filter_thread.lock().unwrap().clone();
            let in_thread = match (&root, event.content.relates_to.as_ref()) {
                (None, _) => true,
                (Some(root), Some(Relation::Thread(thread))) => &thread.event_id == root,
                (Some(_), _) => false,
            };
            let from_bot = room.room_id() == room_id && event.sender == bot && in_thread;
            async move {
                let body = match event.content.msgtype {
                    MessageType::Text(text) => text.body,
                    MessageType::Notice(notice) => notice.body,
                    _ => return,
                };
                if from_bot {
                    let _ = sender.send((body, encryption.is_some()));
                }
            }
        },
    );
    // 同步和对话在同一个任务里并行：matrix-sdk 的同步 future 太深，放进 tokio::spawn 编译器证不出它是 Send。
    let settings = SyncSettings::default().token(first.next_batch);
    let sync = client.sync(settings);
    tokio::pin!(sync);
    let rounds = async {
        for (round, text) in options.texts.iter().enumerate() {
            send_round(
                client,
                &room,
                options,
                &thread,
                &mut replies,
                round + 1,
                text,
            )
            .await?;
        }
        Ok::<_, anyhow::Error>(())
    };
    tokio::select! {
        stopped = &mut sync => bail!("同步中断：{stopped:?}"),
        result = rounds => result,
    }
}

/// 这次运行里的话题根：`--thread <事件 ID>` 直接给，`auto` 时等第一条消息发出后再填。
fn thread_root(options: &Options) -> anyhow::Result<Option<OwnedEventId>> {
    options
        .thread
        .as_deref()
        .filter(|root| *root != "auto")
        .map(|root| {
            root.parse::<OwnedEventId>()
                .context("--thread 不是合法的事件 ID")
        })
        .transpose()
}

/// 以服务器为准（`/keys/query`）确认对方有上传过的设备：本地 crypto store 还没查到对方设备时，发送会
/// 一直等。顺带把对方的设备表拉到本地。
async fn ensure_recipient_devices(client: &Client, user: &OwnedUserId) -> anyhow::Result<()> {
    let mut request = get_keys::v3::Request::new();
    request.device_keys.insert(user.to_owned(), Vec::new());
    let response = client.send(request).await.context("查对方的设备密钥")?;
    let known = response
        .device_keys
        .get(user)
        .is_some_and(|devices| !devices.is_empty());
    if !known {
        bail!("{user} 在服务器上没有上传过设备密钥，发不了加密消息");
    }
    Ok(())
}
