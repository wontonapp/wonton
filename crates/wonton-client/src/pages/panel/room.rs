//! 房间面板的写回：先确认房间还开着，写进房间账号数据，成功后喂回视图。

use super::list::not_in_panel;
use super::*;

impl PagesLink {
    /// 房间面板的改动：写进房间账号数据，成功才算改了（房间面板没有本机文件，离线开的是
    /// 同步到的旧内容）。改动是否合法由调用方先对着当前内容验好；这里只负责写和喂回。
    /// 成功后把新内容喂回去，视图马上跟上；失败显示原因，面板不动。
    pub(in crate::pages) fn write_room_panel(
        &self,
        room_id: &str,
        change: impl FnOnce(&mut RoomPanel) + Send + 'static,
    ) -> Result<(), CoreError> {
        self.assert_room_open(room_id)?;
        let session = self
            .session
            .borrow()
            .clone()
            .ok_or_else(|| CoreError::NotReady {
                reason: l10n!(CATALOG, language(), "panel-not-signed-in"),
            })?;
        let Ok(room_id) = room_id.parse::<OwnedRoomId>() else {
            return Err(invalid(&l10n!(CATALOG, language(), "panel-room-unknown")));
        };
        let view = lock(&self.state)
            .rooms
            .get(room_id.as_str())
            .map(|room| room.view.clone())
            .ok_or_else(not_in_panel)?;
        let weak = lock(&self.weak).clone();
        let sync_problem = self.sync_problem.clone();
        self.runtime.spawn(async move {
            let written = session
                .update_room_panel(&room_id, |raw| {
                    let mut panel: RoomPanel =
                        serde_json::from_value(std::mem::take(raw).into()).unwrap_or_default();
                    change(&mut panel);
                    *raw = serde_json::to_value(panel)
                        .expect("room panel only has serializable fields")
                        .as_object()
                        .cloned()
                        .unwrap_or_default();
                })
                .await;
            match written {
                Ok(content) => {
                    sync_problem.send_replace(None);
                    if let Ok(panel) = serde_json::from_value::<RoomPanel>(content.0.into())
                        && let Some(link) = weak.upgrade()
                    {
                        let _ = link.receive_room_panel(&room_id, panel, &view);
                    }
                }
                Err(error) => {
                    sync_problem.send_replace(Some(error.to_string()));
                }
            }
        });
        Ok(())
    }

    pub(in crate::pages) fn assert_room_open(&self, room_id: &str) -> Result<(), CoreError> {
        let state = lock(&self.state);
        if state.rooms.contains_key(room_id) {
            return Ok(());
        }
        Err(invalid(&l10n!(CATALOG, language(), "panel-room-not-open")))
    }
}
