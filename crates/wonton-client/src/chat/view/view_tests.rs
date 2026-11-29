use std::collections::HashMap;

use wonton_matrix::{
    EntryKind, Membership, Message, MessageBody, RoomInfo, SendStatus, TimelineEntry,
    UploadProgress,
};
use wonton_protocol::{
    BotChatAvailability, BotChatUnavailable, ChatFailure, ChatLayout, CoreError,
    DeviceVerification, EncryptionStatus, FileId, KeyNotice, MessageContent, MessageSummary,
    RecoveryStatus, RichLinkKind, SendState, TimelineContent,
};

use super::*;
use crate::chat::agent_run::BotsView;
use crate::chat::links::LinkTargets;
use crate::chat::read_mark::ReadMark;

fn encryption(recovery: RecoveryStatus, can_verify_with_other_device: bool) -> EncryptionStatus {
    EncryptionStatus {
        verification: DeviceVerification::Unverified,
        recovery,
        recovery_key: None,
        backup_reminder: None,
        can_verify_with_other_device,
        can_reset: false,
        recovery_next_step: wonton_protocol::RecoveryNextStep::None,
        verification_flow: None,
        key_handoff: None,
    }
}

/// 行为：解不开的消息只在账号里有现成的路时给入口；设过备份走恢复密钥，没设过才让别的设备确认。
#[test]
fn the_key_notice_offers_the_way_the_account_actually_has() {
    for (recovery, can_verify, expected) in [
        (
            RecoveryStatus::Incomplete,
            true,
            Some(KeyNotice::EnterRecoveryKey),
        ),
        (
            RecoveryStatus::Incomplete,
            false,
            Some(KeyNotice::EnterRecoveryKey),
        ),
        (
            RecoveryStatus::Disabled,
            true,
            Some(KeyNotice::VerifyWithOtherDevice),
        ),
        (RecoveryStatus::Disabled, false, None),
        (RecoveryStatus::Enabled, true, None),
        (RecoveryStatus::InProgress, true, None),
        (RecoveryStatus::Unknown, true, None),
    ] {
        assert_eq!(
            key_notice(&encryption(recovery, can_verify), true),
            expected,
            "{recovery:?} {can_verify}"
        );
    }
    assert_eq!(
        key_notice(&encryption(RecoveryStatus::Incomplete, true), false),
        None
    );
}

#[test]
fn timeline_exposes_upload_fractions_until_the_bytes_are_up() {
    for (counters, expected) in [
        (None, None),
        (Some((0, 0)), None),
        (Some((8, 0)), None),
        (Some((0, 8)), Some(0.0)),
        (Some((2, 8)), Some(0.25)),
        (Some((4, 8)), Some(0.5)),
        // 字节传完以后换“已保存，等待送达”，不再报 100%。
        (Some((8, 8)), None),
        (Some((9, 8)), None),
        (Some((u64::MAX, 1)), None),
        (Some((u64::MAX, u64::MAX)), None),
    ] {
        let item = timeline_item(
            entry(SendStatus::Sending {
                progress: counters.map(|(current, total)| UploadProgress { current, total }),
            }),
            &ReadMark::default(),
            &LinkTargets::default(),
            &BotsView::default(),
            &super::super::previews::Previews::new(),
        );
        let TimelineContent::Message { message } = item.content else {
            panic!("the message must stay in the timeline");
        };
        assert_eq!(
            message.send_state,
            SendState::Sending { progress: expected }
        );
        if let SendState::Sending {
            progress: Some(value),
        } = message.send_state
        {
            assert!(value.is_finite() && (0.0..=1.0).contains(&value));
        }
        assert!(message.event_id.is_none());
    }
}

fn entry(status: SendStatus) -> TimelineEntry {
    TimelineEntry {
        id: "upload".to_owned(),
        kind: EntryKind::Message(Box::new(Message {
            event_id: None,
            sender: "@owner:wonton.localhost".parse().unwrap(),
            sender_name: "主人".to_owned(),
            is_own: true,
            timestamp_ms: 0,
            status,
            body: MessageBody::Text("attachment".to_owned()),
            custom: Default::default(),
            mentions: Vec::new(),
            agent_run: None,
            thread_root: None,
            thread_replies: None,
            edited: false,
            read_by: Vec::new(),
            reply: None,
            group: None,
            can_redact: true,
            reactions: Vec::new(),
            is_direct: false,
            mentions_me: false,
            sender_avatar: None,
        })),
    }
}

#[test]
fn previews_do_not_show_file_links() {
    let link = FileId::from_bytes([1; 16]).link();
    let links = LinkTargets::default();
    let with_text = summary(MessageBody::Text(format!("给你 {link}")), false, &links);
    assert_eq!(
        with_text,
        MessageSummary::Text {
            text: "给你".to_owned()
        }
    );
    let only_link = summary(MessageBody::Text(link), false, &links);
    assert_eq!(only_link, MessageSummary::Files);
}

/// 行为：消息正文里的链接带着类别进 ViewModel，插件地址认成插件页。
#[test]
fn message_links_carry_their_kind() {
    let targets = crate::chat::links::test_targets(&[(
        "app.grafana",
        "http://app-grafana.home.example:18480/",
    )]);
    let content = message_content(
        MessageBody::Text(
            "看 http://app-grafana.home.example:18480/ 和 example.com，打 +8613800138000。".into(),
        ),
        false,
        &targets,
    );
    let MessageContent::Text { blocks, .. } = content else {
        panic!("文字还是文字");
    };
    let found: Vec<(String, RichLinkKind)> = blocks
        .iter()
        .flat_map(|block| &block.spans)
        .filter_map(|span| {
            span.link
                .as_ref()
                .map(|link| (link.url.clone(), link.kind.clone()))
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                "http://app-grafana.home.example:18480/".to_owned(),
                RichLinkKind::Plugin {
                    plugin_id: "app.grafana".to_owned()
                }
            ),
            ("http://example.com/".to_owned(), RichLinkKind::External),
            ("tel:+8613800138000".to_owned(), RichLinkKind::Phone),
        ]
    );
}

/// 行为：对方服务器没配对、对方公网关是两个原因，给壳时不并成“服务器出错”：前者是还没就绪
/// （配好对再试），后者是暂时连不上（等对方重开）。
#[test]
fn cross_server_failures_keep_their_reason() {
    assert_eq!(
        core_failure(ChatFailure::ServerNotPaired, "对方服务器还没配对".into()),
        CoreError::NotReady {
            reason: "对方服务器还没配对".into()
        }
    );
    assert_eq!(
        core_failure(ChatFailure::PeerPublicAccessOff, "对方公网访问关着".into()),
        CoreError::TransportUnavailable {
            reason: "对方公网访问关着".into()
        }
    );
}

fn direct_room(user: &str) -> RoomInfo {
    RoomInfo {
        room_id: "!r:s".parse().unwrap(),
        name: "Room".into(),
        is_direct: true,
        direct_user_id: Some(user.parse().unwrap()),
        is_encrypted: true,
        membership: Membership::Joined,
        is_friend: false,
        latest: None,
        unread_count: 0,
        unread_mentions: 0,
        call_active: false,
    }
}

#[test]
fn bot_direct_rooms_carry_the_availability_and_people_stay_plain() {
    let mut bots = HashMap::new();
    bots.insert(
        "@private:s".to_owned(),
        BotChatAvailability::Unavailable {
            reason: BotChatUnavailable::OwnerPrivate,
        },
    );
    bots.insert(
        "@revoked:s".to_owned(),
        BotChatAvailability::Unavailable {
            reason: BotChatUnavailable::GrantNotActive,
        },
    );
    bots.insert("@unsure:s".to_owned(), BotChatAvailability::Unknown);
    bots.insert("@mine:s".to_owned(), BotChatAvailability::Available);
    let core: wonton_matrix::OwnedUserId = "@me:s".parse().unwrap();
    for (user, expected) in [
        ("@private:s", Some(bots["@private:s"])),
        ("@revoked:s", Some(bots["@revoked:s"])),
        ("@unsure:s", Some(bots["@unsure:s"])),
        ("@mine:s", Some(bots["@mine:s"])),
        ("@bob:s", None),
    ] {
        let row = room_row(
            direct_room(user),
            &core,
            ChatLayout::default(),
            &bots,
            None,
            false,
        );
        assert_eq!(row.bot_chat, expected, "{user}");
    }
}
