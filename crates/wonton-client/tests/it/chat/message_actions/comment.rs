//! 转发附言：附言被服务器收下才转发，被拒就不发；首尾空白去掉，全是空白当作没带。

use super::*;

/// 附言还没被服务器收下时转发不发；恢复后对方先收到附言、再收到转发的原消息。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn a_forward_waits_for_its_comment() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    phone.connect(&home);
    phone.signed_in().await;
    let bot = home.bot("hermes", "Hermes").await;
    let direct = accept_the_bots_invite(&home, &phone, &bot).await;
    let group = join_group_room(&phone, &bot, "Group").await;
    let bot_direct = bot.open_room(&direct).await.expect("Bot 打开私聊");
    bot_direct
        .send_text("转发这句", &[])
        .await
        .expect("Bot 发文字");
    let mut timeline = Timeline::open(&phone, direct.as_str()).await;
    let (item, _) = timeline
        .until("收到要转发的文字", |item| {
            text_message(item, "转发这句")
        })
        .await;

    let bot_group = bot.open_room(&group).await.expect("Bot 打开群聊");
    home.set_matrix_down(true);
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::ForwardMessage {
                target: TimelineTarget {
                    room_id: direct.to_string(),
                    thread_root: None,
                },
                item_id: item,
                to_room_id: group.to_string(),
                comment: Some("看这个".to_owned()),
            },
        })
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let early = bot_group.messages().await;
    assert!(
        !early
            .iter()
            .any(|message| matches!(&message.body, MessageBody::Text(text) if text == "看这个")),
        "附言还没发出去，转发先到了"
    );

    home.set_matrix_down(false);
    eventually(
        "群里先收到附言、再收到转发的文字",
        bot_group.message_updates().await,
        |messages| {
            let texts: Vec<&str> = messages
                .iter()
                .filter(|message| message.sender.as_str() == OWNER)
                .filter_map(|message| match &message.body {
                    MessageBody::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            (texts == ["看这个", "转发这句"]).then_some(())
        },
    )
    .await;
}

/// 附言被拒：转发不发，原因进 `problem`，对方只收到失败的那条附言，自己这边也没有转发的本地回显。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn a_rejected_comment_stops_the_forward() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    phone.connect(&home);
    phone.signed_in().await;
    let bot = home.bot("hermes", "Hermes").await;
    let direct = accept_the_bots_invite(&home, &phone, &bot).await;
    let group = join_group_room(&phone, &bot, "Group").await;
    let bot_direct = bot.open_room(&direct).await.expect("Bot 打开私聊");
    bot_direct
        .send_text("转发这句", &[])
        .await
        .expect("Bot 发文字");
    let mut timeline = Timeline::open(&phone, direct.as_str()).await;
    let (item, _) = timeline
        .until("收到要转发的文字", |item| {
            text_message(item, "转发这句")
        })
        .await;
    home.refuse_matrix("send/m.room.message", 403, "M_FORBIDDEN");
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::ForwardMessage {
                target: TimelineTarget {
                    room_id: direct.to_string(),
                    thread_root: None,
                },
                item_id: item,
                to_room_id: group.to_string(),
                comment: Some("看这个".to_owned()),
            },
        })
        .unwrap();
    let problem = phone
        .wait_chat("附言被拒", |view| {
            view.problem
                .as_ref()
                .filter(|problem| problem.message.contains("comment_rejected"))
                .cloned()
        })
        .await;
    assert_eq!(problem.reason, ChatFailure::Upstream);
    // 目标房间里也不该有转发的本地回显：真发出去过的话，它会被拒、停成失败的一条留在这里。
    let mut echo = Timeline::open(&phone, group.as_str()).await;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(1);
    while tokio::time::timeout_at(deadline, echo.next()).await.is_ok() {}
    assert!(
        !echo.items.iter().any(|item| matches!(
            &item.content,
            TimelineContent::Message { message }
                if matches!(&message.body, MessageContent::Text { body, .. } if body == "转发这句")
        )),
        "附言失败后转发的本地回显还是出现了：{:?}",
        echo.items
    );

    let bot_group = bot.open_room(&group).await.expect("Bot 打开群聊");
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let messages = bot_group.messages().await;
    assert!(
        !messages.iter().any(|message| {
            matches!(&message.body, MessageBody::Text(text) if text == "转发这句")
        }),
        "附言失败后不应该转发：{messages:?}"
    );
}

/// 附言首尾的空白去掉再发。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn a_padded_comment_arrives_trimmed() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    phone.connect(&home);
    phone.signed_in().await;
    let bot = home.bot("hermes", "Hermes").await;
    let direct = accept_the_bots_invite(&home, &phone, &bot).await;
    let group = join_group_room(&phone, &bot, "Group").await;
    let bot_direct = bot.open_room(&direct).await.expect("Bot 打开私聊");
    bot_direct
        .send_text("转发这句", &[])
        .await
        .expect("Bot 发文字");
    let mut timeline = Timeline::open(&phone, direct.as_str()).await;
    let (item, _) = timeline
        .until("收到要转发的文字", |item| {
            text_message(item, "转发这句")
        })
        .await;

    phone
        .dispatch(forward_to(&direct, &item, &group, Some("  看这个  ")))
        .unwrap();
    let bot_group = bot.open_room(&group).await.expect("Bot 打开群聊");
    eventually(
        "附言去掉首尾空白",
        bot_group.message_updates().await,
        |messages| (own_texts(messages) == ["看这个", "转发这句"]).then_some(()),
    )
    .await;
}

/// 只含空白的附言当作没带：直接转发，目标房间不出现空消息。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn a_blank_comment_is_no_comment() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    phone.connect(&home);
    phone.signed_in().await;
    let bot = home.bot("hermes", "Hermes").await;
    let direct = accept_the_bots_invite(&home, &phone, &bot).await;
    let group = join_group_room(&phone, &bot, "Group").await;
    let bot_direct = bot.open_room(&direct).await.expect("Bot 打开私聊");
    bot_direct
        .send_text("转发这句", &[])
        .await
        .expect("Bot 发文字");
    let mut timeline = Timeline::open(&phone, direct.as_str()).await;
    let (item, _) = timeline
        .until("收到要转发的文字", |item| {
            text_message(item, "转发这句")
        })
        .await;
    let bot_group = bot.open_room(&group).await.expect("Bot 打开群聊");

    phone
        .dispatch(forward_to(&direct, &item, &group, Some(" \n ")))
        .unwrap();
    eventually(
        "空白附言直接转发",
        bot_group.message_updates().await,
        |messages| (own_texts(messages) == ["转发这句"]).then_some(()),
    )
    .await;

    home.refuse_matrix("send/m.room.message", 403, "M_FORBIDDEN");
    phone
        .dispatch(forward_to(&direct, &item, &group, Some("   ")))
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert_eq!(own_texts(&bot_group.messages().await), ["转发这句"]);
}
