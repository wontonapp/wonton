//! 某个房间的传输列表：只列本房间的，别处的只报问题和房间名。

use super::*;

#[test]
fn a_room_lists_its_own_transfers_and_what_went_wrong_elsewhere() {
    let failed = TransferState::Failed {
        reason: FileFailure::StorageFull,
        message: "磁盘放不下".into(),
    };
    let not_sent = TransferState::LinkNotSent {
        reason: FileFailure::ServiceUnavailable,
        message: "发不出去".into(),
    };
    let view = TransfersViewModel {
        active: vec![
            upload_to(Some("!here"), TransferState::Running),
            upload_to(None, TransferState::Paused),
            upload_to(Some("!other"), TransferState::Running),
            upload_to(Some("!other"), TransferState::Paused),
            upload_to(Some("!other"), failed.clone()),
            upload_to(Some("!left"), not_sent.clone()),
        ],
        ..TransfersViewModel::default()
    };
    let listed = view.for_room(
        "!here",
        &[room_row("!other", "妈妈"), room_row("!here", "我")],
    );
    assert_eq!(
        listed.here,
        [
            upload_to(Some("!here"), TransferState::Running),
            upload_to(None, TransferState::Paused),
        ]
    );
    assert_eq!(
        listed.elsewhere,
        [
            TransferElsewhere {
                transfer: upload_to(Some("!other"), failed),
                room_name: Some("妈妈".into()),
            },
            TransferElsewhere {
                transfer: upload_to(Some("!left"), not_sent),
                room_name: None,
            },
        ]
    );
}

/// 下载完的属于触发它的房间，别的房间不列，免得以为当前聊天发生了下载。
#[test]
fn a_finished_download_is_listed_only_in_the_room_that_started_it() {
    let view = TransfersViewModel {
        downloaded: vec![
            download_to(Some("!here")),
            download_to(Some("!other")),
            download_to(None),
        ],
        ..TransfersViewModel::default()
    };
    let listed = view.for_room("!here", &[room_row("!other", "妈妈")]);
    assert_eq!(listed.downloaded, [download_to(Some("!here"))]);
    assert!(listed.here.is_empty() && listed.elsewhere.is_empty());
    let other = view.for_room("!other", &[]);
    assert_eq!(other.downloaded, [download_to(Some("!other"))]);
}
