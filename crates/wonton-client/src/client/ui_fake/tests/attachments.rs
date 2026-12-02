//! 附件区在假数据入口下照真逻辑加、拿。

use super::super::super::ClientCore;
use super::super::chat::ROOM_ID;
use super::common::tray;
use wonton_protocol::{Action, ImageUpload, TimelineAction, TimelineTarget};

/// 附件区在假数据入口下也按真逻辑加、拿：界面测试靠它走完相册加附件的路。
#[tokio::test]
async fn attachments_go_in_and_out_offline() {
    let dir = std::env::temp_dir().join(format!("wonton-ui-fake-tray-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let core = ClientCore::new_ui_fake(dir.to_string_lossy().into_owned()).unwrap();
    let target = TimelineTarget {
        room_id: ROOM_ID.into(),
        thread_root: None,
    };
    let photo = || ImageUpload {
        filename: "photo.png".into(),
        mime_type: "image/png".into(),
        data: vec![1, 2, 3],
        width: Some(4),
        height: Some(3),
        thumbnail: None,
    };
    let first = core.add_image_attachment(target.clone(), photo()).unwrap();
    let second = core.add_image_attachment(target.clone(), photo()).unwrap();
    assert_eq!(tray(&core).await.attachments.len(), 2);
    core.dispatch(Action::Timeline {
        action: TimelineAction::RemoveAttachment {
            target: target.clone(),
            attachment_id: first.clone(),
        },
    })
    .unwrap();
    let view = tray(&core).await;
    assert_eq!(view.attachments.len(), 1);
    assert_eq!(view.attachments[0].id, second);
    // 拿掉的再拿一次才算找不到。
    assert!(
        core.dispatch(Action::Timeline {
            action: TimelineAction::RemoveAttachment {
                target,
                attachment_id: first,
            },
        })
        .is_err()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
