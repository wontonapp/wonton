//! 轮次里的一步：发消息、按需核对撤回、等 Bot 的回复。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, bail};
use matrix_sdk::Client;
use matrix_sdk::room::Room;
use matrix_sdk::ruma::api::client::room::get_room_event;
use matrix_sdk::ruma::events::Mentions;
use matrix_sdk::ruma::events::relation::Thread;
use matrix_sdk::ruma::events::room::message::{
    AddMentions, ReplyMetadata, ReplyWithinThread, RoomMessageEventContent,
};
use matrix_sdk::ruma::{OwnedEventId, OwnedRoomId};
use tokio::sync::mpsc;

use super::{Message, Options, Reply};
use crate::PREFIX;

/// 发一轮：发这条消息、打印事件 ID，`auto` 的第一条当话题根，然后等 Bot 的回声。
pub(super) async fn send_round(
    client: &Client,
    room: &Room,
    options: &Options,
    thread: &Arc<Mutex<Option<OwnedEventId>>>,
    replies: &mut mpsc::UnboundedReceiver<Message>,
    round: usize,
    text: &str,
) -> anyhow::Result<()> {
    let encrypted_room = room.latest_encryption_state().await?.is_encrypted();
    let mut content = RoomMessageEventContent::text_plain(text);
    if let Some(mention) = &options.mention {
        content.mentions = Some(Mentions::with_user_ids([mention.clone()]));
    }
    if let Some(root) = thread.lock().unwrap().clone() {
        // 和桥自己的发送一样走 make_for_thread：带 m.in_reply_to 回退，服务器更认。
        let relation = Thread::plain(root.clone(), root.clone());
        let own = client.user_id().expect("登录后一定有用户 ID");
        content = content.make_for_thread(
            ReplyMetadata::new(&root, own, Some(&relation)),
            ReplyWithinThread::No,
            AddMentions::No,
        );
    }
    let event_id = room.send(content).await.context("发消息")?;
    if options.print_event_id || options.thread.as_deref() == Some("auto") {
        println!("第 {round} 轮：事件 {}", event_id.response.event_id);
    }
    // auto：这一条是话题根，先把它记下来、等一会儿，再发话题里的下一条。
    if options.thread.as_deref() == Some("auto") && thread.lock().unwrap().is_none() {
        *thread.lock().unwrap() = Some(event_id.response.event_id.clone());
        tokio::time::sleep(options.thread_delay).await;
        return Ok(());
    }
    if let Some(seconds) = options.redacted {
        verify_redacted(client, &options.room, &event_id.response.event_id, seconds).await?;
    }
    let wait = options.wait;
    let (body, encrypted) = tokio::time::timeout(
        wait,
        next_reply(replies, options.reply, text, options.match_text.as_deref()),
    )
    .await
    .ok()
    .flatten()
    .with_context(|| {
        format!(
            "第 {round} 轮：{} 秒内没收到 {} 的回复（Bot 没在运行，或者收不到这台设备的消息）",
            wait.as_secs(),
            options.bot
        )
    })?;
    let mode = if encrypted_room { "加密" } else { "明文" };
    if encrypted != encrypted_room {
        bail!(
            "第 {round} 轮：房间{}，回复{}",
            if encrypted_room {
                "加密"
            } else {
                "不加密"
            },
            if encrypted {
                "却是密文"
            } else {
                "却是明文"
            }
        );
    }
    println!("第 {round} 轮：收到{mode}的回复：{body}");
    if let Some(settle) = options.settle {
        while let Ok(Some((body, encrypted))) = tokio::time::timeout(settle, replies.recv()).await {
            if encrypted != encrypted_room {
                bail!(
                    "第 {round} 轮：房间{}，回复{}",
                    if encrypted_room {
                        "加密"
                    } else {
                        "不加密"
                    },
                    if encrypted {
                        "却是密文"
                    } else {
                        "却是明文"
                    }
                );
            }
            println!("第 {round} 轮：又收到{mode}的回复：{body}");
        }
    }
    Ok(())
}

/// 等服务器把这条事件撤回：撤回后 content 是空对象。
async fn verify_redacted(
    client: &Client,
    room_id: &OwnedRoomId,
    event_id: &OwnedEventId,
    timeout: Duration,
) -> anyhow::Result<()> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let request = get_room_event::v3::Request::new(room_id.clone(), event_id.clone());
        let response = client.send(request).await.context("查撤回后的事件")?;
        let value = serde_json::to_value(&response.event).context("解析事件")?;
        let content = value.get("content").cloned().unwrap_or_default();
        if content
            .as_object()
            .is_some_and(|content| content.is_empty())
        {
            println!("已撤回：content={{}}");
            return Ok(());
        }
        if std::time::Instant::now() >= deadline {
            bail!("等到超时也没撤回，content={content}");
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// 下一条符合要求的回复：回声模式要内容对得上，否则要有文字。
async fn next_reply(
    replies: &mut mpsc::UnboundedReceiver<Message>,
    reply: Reply,
    text: &str,
    match_text: Option<&str>,
) -> Option<Message> {
    let expected = format!("{PREFIX}{text}");
    while let Some((body, encrypted)) = replies.recv().await {
        let matches = match reply {
            Reply::Echo => body == expected,
            Reply::Any => !body.trim().is_empty(),
        } && match_text.is_none_or(|needle| body.contains(needle));
        if matches {
            return Some((body, encrypted));
        }
    }
    None
}
