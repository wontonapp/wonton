use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::activity::BotActivity;
use crate::MediaHandle;

/// 资料字段 [`AVATARS_FIELD`](crate::AVATARS_FIELD) 的值。键是 [`BotActivity::key`](crate::BotActivity::key)；不认识的键原样保留，旧 App 忽略它们。主人或 Agent 清掉
/// 全部状态头像时写成空表而不是删掉字段：字段在，核心就不再按清单补默认素材。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateAvatars {
    #[serde(default)]
    pub states: BTreeMap<String, AvatarMedia>,
}

impl StateAvatars {
    /// 这个状态显示哪一个：没写的用 `idle` 的；`idle` 也没有时为空，壳用静态头像。
    pub fn for_state(&self, state: BotActivity) -> Option<&AvatarMedia> {
        self.states
            .get(state.key())
            .or_else(|| self.states.get(BotActivity::Idle.key()))
    }
}

/// 一个头像文件：Matrix 媒体库里的一个 `mxc://`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AvatarMedia {
    /// `mxc://` 地址。
    pub url: String,
    /// 核心按文件头认出的类型，如 `video/mp4`、`image/webp`。
    pub mimetype: String,
    #[serde(rename = "w")]
    pub width: u32,
    #[serde(rename = "h")]
    pub height: u32,
    /// 字节数。
    pub size: u64,
    /// 动图和视频的时长；静态图为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u32>,
    /// 视频的静态首帧（`mxc://`）；没有时壳自己从视频取。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
}

/// 头像文件的种类，壳按它选播放方式。不认识的取值按 [`Still`](Self::Still) 处理，旧 App 只显示静态图。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum AvatarKind {
    /// PNG、JPEG、静态 WebP。
    #[default]
    Still,
    /// GIF、动图 WebP。
    Animated,
    /// MP4（H.264），静音循环。
    Video,
}

/// `kind` 可能缺、可能是不认识的取值（更新或更旧的核心），都落到 [`Still`](AvatarKind::Still)，不让整个头像解析失败。
fn avatar_kind<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<AvatarKind, D::Error> {
    Ok(match String::deserialize(deserializer)?.as_str() {
        "animated" => AvatarKind::Animated,
        "video" => AvatarKind::Video,
        _ => AvatarKind::Still,
    })
}

/// 一个状态的头像。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StateAvatar {
    pub state: BotActivity,
    pub image: AvatarImage,
}

/// 壳要显示的一个头像。字节用 `load_media` 取，视频用 `avatar_file` 取本机文件。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AvatarImage {
    pub media: MediaHandle,
    /// 不认识的取值按静态图处理（见 `avatar_kind`）。
    #[serde(default, deserialize_with = "avatar_kind")]
    pub kind: AvatarKind,
    /// 静态头像（`avatar_url`）不知道宽高，为空。
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// 视频的首帧；没有时壳自己从视频取。
    pub poster: Option<MediaHandle>,
}

/// 在 App 里选好的头像文件，壳已经按 [`MAX_AVATAR_EDGE`](crate::MAX_AVATAR_EDGE) 等裁好、转好。
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AvatarUpload {
    /// 如 `image/jpeg`、`video/mp4`。
    pub mime_type: String,
    pub data: Vec<u8>,
    /// 视频的首帧，JPEG；壳取不到时为空。
    pub poster: Option<Vec<u8>>,
}

impl std::fmt::Debug for AvatarUpload {
    /// 只打字节数。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AvatarUpload")
            .field("mime_type", &self.mime_type)
            .field("bytes", &self.data.len())
            .field("poster_bytes", &self.poster.as_ref().map(Vec::len))
            .finish()
    }
}
