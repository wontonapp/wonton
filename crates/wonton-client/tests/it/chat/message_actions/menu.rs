//! 长按菜单跟发送状态和本账号的权限走；撤回对双方都生效。

use super::*;

/// 普通成员：自己的消息能撤回，别人的不能，撤回别人的当场被拒、那条还在；升为管理员后别人的也能撤回。撤回后双方都是
/// 已撤回。还没发出去的本地回显只有复制。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn the_menu_follows_power_and_a_redaction_reaches_both_sides() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    phone.connect(&home);
    phone.signed_in().await;
    let bot = home.bot("hermes", "Hermes").await;
    let room_id = join_group_room(&phone, &bot, "Group").await;
    let room = room_id.to_string();
    let bot_room = bot.open_room(&room_id).await.expect("Bot 打开群聊");
    bot_room
        .send_text("Bot 说的话", &[])
        .await
        .expect("Bot 发文字");
    let mut timeline = Timeline::open(&phone, &room).await;

    rejected_echo_only_copies(&phone, &mut timeline, &room).await;
    let send = |body: &str| Action::Timeline {
        action: TimelineAction::SendText {
            target: TimelineTarget {
                room_id: room.clone(),
                thread_root: None,
            },
            body: body.to_owned(),
            reply_to: None,
            mentions: vec![],
        },
    };
    phone.dispatch(send("主人说的话")).unwrap();
    let (own_item, own) = timeline
        .until("自己的消息发出去", |item| {
            text_message(item, "主人说的话").filter(|(_, m)| m.event_id.is_some())
        })
        .await;
    let (bots_item, bots) = timeline
        .until("收到 Bot 的消息", |item| {
            text_message(item, "Bot 说的话")
        })
        .await;
    assert_eq!(
        kinds(&own.actions),
        ["reply", "copy", "edit", "forward", "redact"]
    );
    assert_eq!(kinds(&bots.actions), ["reply", "copy", "forward"]);

    let redact = |item_id: &str| Action::Timeline {
        action: TimelineAction::RedactMessage {
            target: TimelineTarget {
                room_id: room.clone(),
                thread_root: None,
            },
            item_id: item_id.to_owned(),
        },
    };
    let refused = phone.dispatch(redact(&bots_item));
    assert!(
        matches!(refused, Err(CoreError::InvalidInput { .. })),
        "普通成员撤回别人的消息应当场被拒：{refused:?}"
    );

    promote(&bot_room, OWNER).await;
    timeline
        .until("升为管理员后 Bot 的消息能撤回", |item| {
            text_message(item, "Bot 说的话")
                .filter(|(_, m)| m.actions.contains(&MessageAction::Redact))
        })
        .await;
    phone.dispatch(redact(&bots_item)).unwrap();
    phone.dispatch(redact(&own_item)).unwrap();

    let ids = [own.event_id.unwrap(), bots.event_id.unwrap()];
    timeline
        .until_items("两条在主人这边都撤回了", |items| {
            ids.iter()
                .all(|id| {
                    items
                        .iter()
                        .filter_map(|item| by_event(item, id))
                        .any(|m| m.body == MessageContent::Redacted && m.actions.is_empty())
                })
                .then_some(())
        })
        .await;
    eventually(
        "两条在 Bot 那边都撤回了",
        bot_room.message_updates().await,
        |messages| {
            ids.iter()
                .all(|id| {
                    messages.iter().any(|m| {
                        m.event_id.as_ref().map(|e| e.as_str()) == Some(id.as_str())
                            && m.body == MessageBody::Redacted
                    })
                })
                .then_some(())
        },
    )
    .await;
}
