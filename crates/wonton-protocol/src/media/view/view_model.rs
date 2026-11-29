//! 壳渲染任务和播放页用的视图。

use serde::{Deserialize, Serialize};

use super::super::session::{PlaybackPlan, PlaybackSession, Queue};
use super::super::task::{ItemState, MediaFailure, Progress, TaskId, TaskKind, TaskState};

/// 壳渲染任务用；文案只放类别不给句子（壳按类别出字）。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct MediaViewModel {
    pub tasks: Vec<TaskView>,
    /// 还没从服务器取到时为空，不拿零冒充。
    pub quota: Option<QuotaView>,
    /// 最近一次和服务器对齐没成的原因；成了就清掉。
    pub failure: Option<MediaFailure>,
}

/// 任务列表的一项。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TaskView {
    pub id: TaskId,
    pub kind: TaskKind,
    pub title: String,
    pub state: TaskState,
    pub progress: Progress,
    pub failure: Option<MediaFailure>,
    /// 逐项条目（一次最多 100 条，多的用 cursor 翻）
    pub items: Vec<ItemView>,
    pub items_cursor: Option<String>,
}

/// 任务里的一个上传项。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ItemView {
    pub item_id: String,
    pub name: String,
    pub state: ItemState,
    pub upload_offset: u64,
}

/// 两本账各一项，壳才知道去清哪边
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuotaView {
    pub provider_upload: QuotaEntry,
    pub device_offline: QuotaEntry,
}

/// 一本账：用了多少、上限多少。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuotaEntry {
    pub used: u64,
    pub limit: Option<u64>,
}

/// 播放页的视图：会话、队列和当前计划。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PlaybackViewModel {
    pub session: PlaybackSession,
    /// 还没从服务器取到时为空。
    pub queue: Option<Queue>,
    pub plan: Option<PlaybackPlan>,
    /// 这台设备最近一次播放动作没成的原因；换会话或下一次成了就清掉。
    pub failure: Option<MediaFailure>,
}

#[cfg(test)]
#[path = "view_model_tests.rs"]
mod view_model_tests;
