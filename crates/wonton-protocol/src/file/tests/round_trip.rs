//! 卡片、传输和操作经 JSON 往返。

use super::*;

#[test]
fn cards_transfers_and_actions_round_trip_through_json() {
    let info = FileInfo {
        id: id(),
        name: "a.txt".into(),
        mime_type: None,
        size: None,
        source: FileSource::Device,
        has_thumbnail: false,
    };
    for card in [
        FileCard::Loading,
        FileCard::Ready { info },
        FileCard::Failed {
            reason: FileFailure::NotShared,
            message: "没有分享给你".into(),
        },
    ] {
        assert_eq!(round_trip(&card), card);
    }
    for state in [
        TransferState::Running,
        TransferState::Paused,
        TransferState::Done,
        TransferState::LinkNotSent {
            reason: FileFailure::ServiceUnavailable,
            message: "Matrix 服务器连不上".into(),
        },
        TransferState::Failed {
            reason: FileFailure::StorageFull,
            message: "磁盘放不下".into(),
        },
    ] {
        let transfer = Transfer {
            id: "local-1".into(),
            file: None,
            name: "a.mov".into(),
            direction: TransferDirection::Upload,
            room: Some("!room:home.example".into()),
            transferred_bytes: 1024,
            total_bytes: Some(4096),
            state,
            paused_because: Some("连不上 tusd".into()),
            destination: None,
            actions: vec![TransferAction::ResendLink, TransferAction::StopSending],
        };
        assert_eq!(round_trip(&transfer), transfer);
    }
    for tap in [
        FileCardAction::Play,
        FileCardAction::Download,
        FileCardAction::Open {
            path: "/data/downloads/a.mov".into(),
        },
        FileCardAction::Wait,
    ] {
        let actions = FileCardActions {
            tap: tap.clone(),
            open_elsewhere: Some(tap),
            download: None,
        };
        assert_eq!(round_trip(&actions), actions);
    }
    let view = TransfersViewModel {
        active: Vec::new(),
        downloaded: Vec::new(),
        uploaded: Vec::new(),
        problem: Some(FileProblem {
            operation: FileOperation::Delete,
            file: id(),
            reason: FileFailure::FileChanged,
            message: "已经是别的文件了".into(),
        }),
    };
    assert_eq!(round_trip(&view), view);
}

#[test]
fn file_actions_round_trip_through_json() {
    for action in [
        Action::Files {
            action: FileAction::UploadFile {
                source: UploadSource::Opaque {
                    handle: "content://media/external/images/1".into(),
                },
                name: "a.jpg".into(),
                mime_type: Some("image/jpeg".into()),
                room: Some("!room:home.example".into()),
            },
        },
        Action::Files {
            action: FileAction::UploadFile {
                source: UploadSource::Path {
                    path: "/tmp/a.mov".into(),
                },
                name: "a.mov".into(),
                mime_type: None,
                room: None,
            },
        },
        Action::Files {
            action: FileAction::DownloadFile {
                id: id(),
                room: "!bot:home".into(),
            },
        },
        Action::Files {
            action: FileAction::CancelTransfer {
                id: "local-1".into(),
            },
        },
        Action::Files {
            action: FileAction::DismissTransfer {
                id: "local-1".into(),
                delete_local_file: true,
            },
        },
        Action::Files {
            action: FileAction::ResendFileLink {
                id: "local-1".into(),
            },
        },
        Action::Files {
            action: FileAction::DeleteFile { id: id() },
        },
        Action::Files {
            action: FileAction::SendFileToDevices { id: id() },
        },
        Action::Files {
            action: FileAction::GrantFileToRoom {
                id: id(),
                room: "!room:home.example".into(),
            },
        },
        Action::Files {
            action: FileAction::DismissFileProblem,
        },
    ] {
        assert_eq!(round_trip(&action), action);
    }
}
