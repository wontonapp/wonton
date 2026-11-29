use serde::{Deserialize, Serialize};

use super::super::{MediaFailure, known_or_other};
use super::Album;

/// `GET /library` 的回包：这个提供方接哪些写操作。只读的源回空表，壳不出对应按钮；
/// 发来不在表里的动作，提供方回 `protocol`。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct LibraryFeatures {
    #[serde(default)]
    pub actions: Vec<LibraryActionKind>,
}

/// 写操作的种类，同 [`LibraryAction`] 的 `kind`。新版本新加的种类落 `Other`。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LibraryActionKind {
    Favorite,
    CreateAlbum,
    AddToAlbum,
    RemoveFromAlbum,
    ShareAlbum,
    Trash,
    Restore,
    Other(String),
}

known_or_other!(LibraryActionKind {
    Favorite => "favorite",
    CreateAlbum => "create_album",
    AddToAlbum => "add_to_album",
    RemoveFromAlbum => "remove_from_album",
    ShareAlbum => "share_album",
    Trash => "trash",
    Restore => "restore",
});

/// 用户在原生页上的写操作。本人点的、可撤，不发确认卡片（ADR-0024）；Agent 走插件自己的 MCP 工具。
/// 提供方认不得、或不在它 [`LibraryFeatures`] 里，就回 `protocol`，不静默忽略。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum LibraryAction {
    Favorite {
        ids: Vec<String>,
        favorite: bool,
    },
    CreateAlbum {
        title: String,
        #[serde(default)]
        ids: Vec<String>,
        /// 建好就共享给的本机用户名
        #[serde(default)]
        share_with: Vec<String>,
    },
    AddToAlbum {
        album: String,
        ids: Vec<String>,
    },
    RemoveFromAlbum {
        album: String,
        ids: Vec<String>,
    },
    /// 共享给家人；`people` 是本机用户名，已在的不重复加
    ShareAlbum {
        album: String,
        people: Vec<String>,
    },
    /// 进回收站，不是永久删
    Trash {
        ids: Vec<String>,
    },
    Restore {
        ids: Vec<String>,
    },
}

impl LibraryAction {
    pub fn kind(&self) -> LibraryActionKind {
        match self {
            Self::Favorite { .. } => LibraryActionKind::Favorite,
            Self::CreateAlbum { .. } => LibraryActionKind::CreateAlbum,
            Self::AddToAlbum { .. } => LibraryActionKind::AddToAlbum,
            Self::RemoveFromAlbum { .. } => LibraryActionKind::RemoveFromAlbum,
            Self::ShareAlbum { .. } => LibraryActionKind::ShareAlbum,
            Self::Trash { .. } => LibraryActionKind::Trash,
            Self::Restore { .. } => LibraryActionKind::Restore,
        }
    }
}

/// 写操作的结果。`failed` 是没成的那几条和原因（别人的照片、不在了的条目），成了的不列；上游整批
/// 全有或全无时，提供方先把做不了的挑出来进 `failed`，再做其余的。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LibraryActionResult {
    pub changed: u32,
    /// 建相册、改相册时回新的相册
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<Album>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<ActionFailure>,
}

/// 一条没成。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ActionFailure {
    pub id: String,
    pub failure: MediaFailure,
}
