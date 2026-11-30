//! 叫醒睡着的设备去取命令的推送，以及核发给设备的命令。

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::action::MediaAction;

/// 叫醒睡着的设备去取命令的推送（ADR-0113 第 5 节）。明文是 `{"server": …, "media_command": {"seq": N}}`，
/// 只带 `seq`、不带命令内容：设备醒来照常 `GET /commands` 拉，命令只从那里来。
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct MediaCommandPush {
    pub seq: u64,
}

/// 推送明文里 [`MediaCommandPush`] 那一段的字段名。
pub const MEDIA_COMMAND_PUSH_FIELD: &str = "media_command";

/// 核发给设备的命令，`command_id` 幂等，`seq` 单调。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeviceCommand {
    pub command_id: Uuid,
    pub seq: u64,
    pub body: MediaAction,
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod command_tests;
