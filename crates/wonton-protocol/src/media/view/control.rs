//! 播放控制动作和停播原因，认不得的取值落 `Other`。

use serde::{Deserialize, Serialize};

use super::super::known_or_other;

/// 播放控制动作。新版本新加的动作落在 `Other`，只留原值，载荷丢弃。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ControlOp {
    Play,
    Pause,
    Resume,
    SeekMs(u64),
    Next,
    Prev,
    Volume(u8),
    SetAudio(u16),
    SetSubtitle(Option<u16>),
    /// 新版本新加的动作，原值在里。
    Other(String),
}

/// 停播的原因。新版本新加的原因落在 `Other`。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum StopReason {
    User,
    Agent,
    TakenOver,
    Finished,
    Error,
    /// 这个人退出了家庭，核心替他停的。
    Removed,
    /// 新版本新加的原因，原值在里。
    Other(String),
}

known_or_other!(StopReason {
    User => "user",
    Agent => "agent",
    TakenOver => "taken_over",
    Finished => "finished",
    Error => "error",
    Removed => "removed",
});

impl Serialize for ControlOp {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Play => serializer.serialize_str("play"),
            Self::Pause => serializer.serialize_str("pause"),
            Self::Resume => serializer.serialize_str("resume"),
            Self::SeekMs(ms) => serializer.serialize_newtype_variant("ControlOp", 3, "seek_ms", ms),
            Self::Next => serializer.serialize_str("next"),
            Self::Prev => serializer.serialize_str("prev"),
            Self::Volume(volume) => {
                serializer.serialize_newtype_variant("ControlOp", 6, "volume", volume)
            }
            Self::SetAudio(track) => {
                serializer.serialize_newtype_variant("ControlOp", 7, "set_audio", track)
            }
            Self::SetSubtitle(track) => {
                serializer.serialize_newtype_variant("ControlOp", 8, "set_subtitle", track)
            }
            Self::Other(raw) => serializer.serialize_str(raw),
        }
    }
}

impl<'de> Deserialize<'de> for ControlOp {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(match value {
            serde_json::Value::String(raw) => match raw.as_str() {
                "play" => Self::Play,
                "pause" => Self::Pause,
                "resume" => Self::Resume,
                "next" => Self::Next,
                "prev" => Self::Prev,
                _ => Self::Other(raw),
            },
            serde_json::Value::Object(fields) if fields.len() == 1 => {
                let (key, raw) = fields.into_iter().next().expect("刚判过只有一个键");
                match key.as_str() {
                    "seek_ms" => Self::SeekMs(lift(raw)?),
                    "volume" => Self::Volume(lift(raw)?),
                    "set_audio" => Self::SetAudio(lift(raw)?),
                    "set_subtitle" => Self::SetSubtitle(lift(raw)?),
                    _ => Self::Other(key),
                }
            }
            other => {
                return Err(serde::de::Error::custom(format!(
                    "播放控制应该是字符串或单键对象，拿到 {other}"
                )));
            }
        })
    }
}

fn lift<T: serde::de::DeserializeOwned, E: serde::de::Error>(
    value: serde_json::Value,
) -> Result<T, E> {
    serde_json::from_value(value).map_err(E::custom)
}

#[cfg(test)]
#[path = "control_tests.rs"]
mod control_tests;
