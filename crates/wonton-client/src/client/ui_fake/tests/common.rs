//! 各行为子模块共用：输入框订阅的取帧夹具。

use super::super::super::ClientCore;
use super::super::chat::ROOM_ID;
use wonton_protocol::{ComposerViewModel, TimelineTarget};

pub(super) async fn tray(core: &ClientCore) -> ComposerViewModel {
    let target = TimelineTarget {
        room_id: ROOM_ID.into(),
        thread_root: None,
    };
    let subscription = core.subscribe_composer(target).unwrap();
    subscription.next().await.unwrap()
}
