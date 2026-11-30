//! 壳和核之间的动作与队列改动，认不得的动作落 `Other` 让旧壳跳过那一条。

use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize};

use super::super::session::{PlaybackSessionId, QueueMode, Revision};
use super::super::task::{Person, TaskId};
use super::super::{MediaItemRef, MediaKind};
use super::control::{ControlOp, StopReason};

/// 队列改动。内部标记放不下序列和模式，载荷另起 `value` 键。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case", tag = "op", content = "value")]
// 形状照接口清单；装箱会改公开类型和绑定，不值当。
#[allow(clippy::large_enum_variant)]
pub enum QueueOp {
    Read,
    Enqueue {
        at: Option<usize>,
        item: MediaItemRef,
    },
    Remove {
        index: usize,
    },
    Jump {
        index: usize,
    },
    Clear,
    SetMode(QueueMode),
    /// 整条换掉（“从这首起放这张专辑”）：一次请求换成 `entries`，`cursor` 指向要放的那一项，空着指第一项；
    /// 越界和 `Jump` 一样回错、队列不动。`entries` 为空等于 `Clear`（`cursor` 也得空）。条目的 `source` 照
    /// `Enqueue` 的规矩；模式不变。版本比对和别的改动一样：撞上别处先改回 409 和当前队列。
    Replace {
        entries: Vec<MediaItemRef>,
        cursor: Option<usize>,
    },
}

/// 下载完的一项，带本机路径。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DoneItem {
    pub item: MediaItemRef,
    pub local_path: Option<String>,
}

/// 壳→核的动作与核→设备的命令是同一个类型。新版本新加的动作落在 `Other`，旧壳跳过那一条、同批其他
/// 命令照常执行。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[allow(clippy::large_enum_variant)]
pub enum MediaAction {
    StartUpload {
        task: TaskId,
    },
    StartDownload {
        task: TaskId,
    },
    Playback {
        session: PlaybackSessionId,
    },
    Control {
        session: PlaybackSessionId,
        ctl: ControlOp,
    },
    Stop {
        session: PlaybackSessionId,
        reason: StopReason,
    },
    Queue {
        person: Person,
        revision: Revision,
        op: QueueOp,
    },
    /// 立即跑一次备份（`wonton__backup_now`）：设备照自己的备份设置挑出还没传的，建一个上传任务，回执的
    /// `task` 带它。`kinds` 空着是这台设备上开了备份的全部种类。
    Backup {
        kinds: Vec<MediaKind>,
    },
    /// 删掉这台设备上这几项的离线副本（`wonton__media_delete`）。删完设备照常 `PUT /offline` 报一次占用。
    DeleteOffline {
        items: Vec<MediaItemRef>,
    },
    /// 新版本新加的动作，原值在里，载荷丢弃。
    Other(String),
}

/// 认得的动作；未知 `kind` 落到 [`MediaAction::Other`]。
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
#[allow(clippy::large_enum_variant)]
enum KnownMediaAction {
    StartUpload {
        task: TaskId,
    },
    StartDownload {
        task: TaskId,
    },
    Playback {
        session: PlaybackSessionId,
    },
    Control {
        session: PlaybackSessionId,
        ctl: ControlOp,
    },
    Stop {
        session: PlaybackSessionId,
        reason: StopReason,
    },
    Queue {
        person: Person,
        revision: Revision,
        op: QueueOp,
    },
    Backup {
        kinds: Vec<MediaKind>,
    },
    DeleteOffline {
        items: Vec<MediaItemRef>,
    },
}

impl From<KnownMediaAction> for MediaAction {
    fn from(action: KnownMediaAction) -> Self {
        match action {
            KnownMediaAction::StartUpload { task } => Self::StartUpload { task },
            KnownMediaAction::StartDownload { task } => Self::StartDownload { task },
            KnownMediaAction::Playback { session } => Self::Playback { session },
            KnownMediaAction::Control { session, ctl } => Self::Control { session, ctl },
            KnownMediaAction::Stop { session, reason } => Self::Stop { session, reason },
            KnownMediaAction::Queue {
                person,
                revision,
                op,
            } => Self::Queue {
                person,
                revision,
                op,
            },
            KnownMediaAction::Backup { kinds } => Self::Backup { kinds },
            KnownMediaAction::DeleteOffline { items } => Self::DeleteOffline { items },
        }
    }
}

impl Serialize for MediaAction {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        match self {
            Self::StartUpload { task } => {
                map.serialize_entry("kind", "start_upload")?;
                map.serialize_entry("task", task)?;
            }
            Self::StartDownload { task } => {
                map.serialize_entry("kind", "start_download")?;
                map.serialize_entry("task", task)?;
            }
            Self::Playback { session } => {
                map.serialize_entry("kind", "playback")?;
                map.serialize_entry("session", session)?;
            }
            Self::Control { session, ctl } => {
                map.serialize_entry("kind", "control")?;
                map.serialize_entry("session", session)?;
                map.serialize_entry("ctl", ctl)?;
            }
            Self::Stop { session, reason } => {
                map.serialize_entry("kind", "stop")?;
                map.serialize_entry("session", session)?;
                map.serialize_entry("reason", reason)?;
            }
            Self::Queue {
                person,
                revision,
                op,
            } => {
                map.serialize_entry("kind", "queue")?;
                map.serialize_entry("person", person)?;
                map.serialize_entry("revision", revision)?;
                map.serialize_entry("op", op)?;
            }
            Self::Backup { kinds } => {
                map.serialize_entry("kind", "backup")?;
                map.serialize_entry("kinds", kinds)?;
            }
            Self::DeleteOffline { items } => {
                map.serialize_entry("kind", "delete_offline")?;
                map.serialize_entry("items", items)?;
            }
            Self::Other(raw) => map.serialize_entry("kind", raw)?,
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for MediaAction {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let kind = value
            .get("kind")
            .and_then(|kind| kind.as_str())
            .map(str::to_owned)
            .ok_or_else(|| serde::de::Error::missing_field("kind"))?;
        let known = matches!(
            kind.as_str(),
            "start_upload"
                | "start_download"
                | "playback"
                | "control"
                | "stop"
                | "queue"
                | "backup"
                | "delete_offline"
        );
        if known {
            KnownMediaAction::deserialize(value)
                .map(Self::from)
                .map_err(serde::de::Error::custom)
        } else {
            Ok(Self::Other(kind))
        }
    }
}

#[cfg(test)]
#[path = "action_tests.rs"]
mod action_tests;
