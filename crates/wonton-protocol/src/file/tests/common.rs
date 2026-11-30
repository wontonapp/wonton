//! 各行为子模块共用：合法的编号和链接、JSON 往返、上传和下载记录、房间行。

use super::*;

pub(crate) const ID: &str = "aaaqeayeaudaocajbifqydiob4";
pub(crate) const OTHER_ID: &str = "77777777777777777777777774";

pub(crate) fn id() -> FileId {
    ID.parse().unwrap()
}

pub(crate) fn other_id() -> FileId {
    OTHER_ID.parse().unwrap()
}

pub(crate) fn link() -> String {
    format!("wonton://file/{ID}")
}

pub(crate) fn round_trip<T: Serialize + DeserializeOwned>(value: &T) -> T {
    serde_json::from_str(&serde_json::to_string(value).unwrap()).unwrap()
}

pub(crate) fn upload_to(room: Option<&str>, state: TransferState) -> Transfer {
    Transfer {
        id: "local-1".into(),
        file: None,
        name: "a.mov".into(),
        direction: TransferDirection::Upload,
        room: room.map(str::to_owned),
        transferred_bytes: 0,
        total_bytes: None,
        state,
        paused_because: None,
        destination: None,
        actions: Vec::new(),
    }
}

pub(crate) fn room_row(room_id: &str, name: &str) -> RoomRow {
    RoomRow {
        unread_mentions: 0,
        layout: Default::default(),
        call_active: false,
        room_id: room_id.into(),
        name: name.into(),
        is_direct: true,
        direct_user_id: None,
        plugin: None,
        bot_chat: None,
        bot: None,
        is_encrypted: true,
        is_read_only: false,
        membership: crate::RoomMembership::Joined,
        preview: None,
        side_chats: false,
        unread_count: 0,
    }
}

pub(crate) fn download_to(room: Option<&str>) -> Transfer {
    Transfer {
        direction: TransferDirection::Download,
        state: TransferState::Done,
        destination: Some("/data/downloads/a.mov".into()),
        ..upload_to(room, TransferState::Done)
    }
}
