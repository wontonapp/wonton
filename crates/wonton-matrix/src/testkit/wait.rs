//! 等异步结果的工具：从流里等一项、等房间列表里的一行。

use std::{fmt::Debug, time::Duration};

use crate::{MatrixSession, RoomInfo};
use futures_util::{Stream, StreamExt};

/// 等待异步结果的上限。正常情况下一两秒内就有结果；吊销设备后同步要等进行中的长轮询返回。
pub(crate) const WAIT: Duration = Duration::from_secs(60);

/// 等流里出现满足条件的一项，返回 `check` 取出的结果；超时就失败并打印最后一项。
pub async fn eventually<T: Debug, R>(
    what: &str,
    stream: impl Stream<Item = T>,
    mut check: impl FnMut(&T) -> Option<R>,
) -> R {
    let mut last = None;
    let waiting = async {
        let mut stream = std::pin::pin!(stream);
        while let Some(item) = stream.next().await {
            if let Some(found) = check(&item) {
                return Some(found);
            }
            last = Some(item);
        }
        None
    };
    match tokio::time::timeout(WAIT, waiting).await {
        Ok(Some(found)) => found,
        Ok(None) => panic!("{what}：流已结束，最后一项：{last:#?}"),
        Err(_) => panic!("{what}：{WAIT:?} 内没有等到，最后一项：{last:#?}"),
    }
}

/// 等房间列表里 `room_id` 这一行满足条件，返回这一行；列表只跟着同步到的事件变，不是定时重试。
pub async fn wait_for_room(
    session: &MatrixSession,
    what: &str,
    room_id: &matrix_sdk::ruma::OwnedRoomId,
    mut check: impl FnMut(&RoomInfo) -> bool,
) -> RoomInfo {
    eventually(what, session.rooms().await.expect("房间列表"), |rooms| {
        rooms
            .iter()
            .find(|row| &row.room_id == room_id && check(row))
            .cloned()
    })
    .await
}
