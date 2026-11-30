//! 标为已读、等恢复自动开启。

use wonton_client::{Action, RecoveryStatus, SecretString};
use wonton_matrix::OwnedRoomId;
use wonton_protocol::{TimelineAction, TimelineTarget};

use super::super::support::Phone;

/// 标为已读后未读清零；等待自动开启恢复并得到恢复密钥。
pub(crate) async fn read_and_wait_for_recovery(
    phone: &Phone,
    room_id: &OwnedRoomId,
) -> SecretString {
    let target = TimelineTarget {
        room_id: room_id.to_string(),
        thread_root: None,
    };
    phone.wait_ready().await;
    let timeline = phone.subscribe_timeline(target.clone()).await.unwrap();
    timeline.set_scroll(wonton_client::TimelineScroll::Bottom);
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::MarkRead { target },
        })
        .unwrap();
    phone
        .wait_chat("未读清零", |view| {
            view.rooms
                .iter()
                .any(|row| row.room_id == room_id.as_str() && row.unread_count == 0)
                .then_some(())
        })
        .await;
    drop(timeline);
    phone
        .wait_chat("恢复自动开启", |view| {
            (view.encryption.recovery == RecoveryStatus::Enabled)
                .then(|| view.encryption.recovery_key.clone())
                .flatten()
        })
        .await
}
