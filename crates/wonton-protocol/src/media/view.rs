//! 壳渲染的视图、核发给设备的命令，以及壳和核之间、核和设备之间的动作类型。
//!
//! 取值认不出时落 `Other`，原值留着；认不得的动作旧壳跳过那一条（见 [`MediaAction`]）。

/// 动作和队列改动。
mod action;
/// 核发给设备的命令和叫醒推送。
mod command;
/// 播放控制与停播原因。
mod control;
/// 导出的媒体操作没做成。
mod error;
/// 壳渲染的视图。
mod view_model;

pub use action::{DoneItem, MediaAction, QueueOp};
pub use command::{DeviceCommand, MEDIA_COMMAND_PUSH_FIELD, MediaCommandPush};
pub use control::{ControlOp, StopReason};
pub use error::MediaError;
pub use view_model::{
    ItemView, MediaViewModel, PlaybackViewModel, QuotaEntry, QuotaView, TaskView,
};
