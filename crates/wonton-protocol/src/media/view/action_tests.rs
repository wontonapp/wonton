//! 契约测试：动作往返、未知动作落 `Other`，一批命令里夹着未知的也照常读。

use uuid::Uuid;

use super::super::command::DeviceCommand;
use super::*;

#[test]
fn every_media_action_roundtrips() {
    let actions = [
        MediaAction::StartUpload { task: Uuid::nil() },
        MediaAction::StartDownload { task: Uuid::nil() },
        MediaAction::Playback {
            session: Uuid::nil(),
        },
        MediaAction::Control {
            session: Uuid::nil(),
            ctl: ControlOp::SeekMs(42_000),
        },
        MediaAction::Control {
            session: Uuid::nil(),
            ctl: ControlOp::SetSubtitle(None),
        },
        MediaAction::Stop {
            session: Uuid::nil(),
            reason: StopReason::Finished,
        },
        MediaAction::Queue {
            person: "Alice".into(),
            revision: 4,
            op: QueueOp::Clear,
        },
        MediaAction::Backup {
            kinds: vec![MediaKind::Photo],
        },
        MediaAction::Backup { kinds: Vec::new() },
        MediaAction::DeleteOffline {
            items: vec![crate::media::MediaItemRef {
                id: "v1".into(),
                kind: MediaKind::Video,
                title: "第一集".into(),
                artist: None,
                album: None,
                artwork_url: None,
                duration_ms: None,
                series: None,
                index: None,
                played: false,
                starred: false,
                source: None,
            }],
        },
    ];
    for action in actions {
        let json = serde_json::to_value(&action).unwrap();
        let back: MediaAction = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), json);
    }
}

#[test]
fn unknown_media_action_variant_is_other_and_skippable() {
    let json = serde_json::json!({"kind": "beam_me_up", "session": Uuid::nil()});
    let action: MediaAction = serde_json::from_value(json).unwrap();
    assert_eq!(action, MediaAction::Other("beam_me_up".into()));
    assert_eq!(
        serde_json::to_value(&action).unwrap(),
        serde_json::json!({"kind": "beam_me_up"})
    );
}

#[test]
fn a_batch_of_commands_survives_an_unknown_one() {
    let batch = serde_json::json!([
        {
            "command_id": Uuid::nil(),
            "seq": 1,
            "body": {"kind": "playback", "session": Uuid::nil()},
        },
        {
            "command_id": Uuid::nil(),
            "seq": 2,
            "body": {"kind": "beam_me_up", "session": Uuid::nil()},
        },
    ]);
    let commands: Vec<DeviceCommand> = serde_json::from_value(batch).unwrap();
    assert_eq!(commands.len(), 2);
    assert_eq!(commands[1].body, MediaAction::Other("beam_me_up".into()));
}
