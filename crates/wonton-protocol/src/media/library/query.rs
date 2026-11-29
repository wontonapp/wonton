use serde::{Deserialize, Serialize};

use super::super::provider::segment;
use super::super::{MediaKind, Timestamp, known_or_other};
use super::PATH_LIBRARY_SEARCH;

/// 搜索的查询串（[`SearchQuery::path`]）；都可省，全省就是报错（提供方回 `protocol`）。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct SearchQuery {
    /// 画面描述（按内容搜）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    /// 人物 id，逗号分隔
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<String>,
    /// 地名（城市、地区或国家）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<MediaKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// 取哪一档字节。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Rendition {
    /// 网格用的小图（短边约 250 像素）
    Thumbnail,
    /// 大图页用的预览（短边约 1440 像素）
    Preview,
    /// 原件，存到手机、分享出去用
    Original,
    /// 视频的手机能播版本（提供方转码过的；没有转码就是原件）
    Playback,
    /// 实况/动态照片的动态部分
    Live,
    /// 新版本新加的档位，原值在里。
    Other(String),
}

known_or_other!(Rendition {
    Thumbnail => "thumbnail",
    Preview => "preview",
    Original => "original",
    Playback => "playback",
    Live => "live",
});

impl SearchQuery {
    /// 拼成 `/library/search?…`：只带有值的参数，值按查询串转义。
    pub fn path(&self) -> String {
        let kind = self.kind.as_ref().map(|kind| match kind {
            MediaKind::Photo => "photo".to_owned(),
            MediaKind::Video => "video".to_owned(),
            MediaKind::Audio => "audio".to_owned(),
            MediaKind::Other(raw) => raw.clone(),
        });
        let pairs = [
            ("q", self.q.clone()),
            ("people", self.people.clone()),
            ("place", self.place.clone()),
            ("from", self.from.map(|at| at.to_string())),
            ("to", self.to.map(|at| at.to_string())),
            ("kind", kind),
            ("favorite", self.favorite.map(|on| on.to_string())),
            ("cursor", self.cursor.clone()),
        ];
        let query: Vec<String> = pairs
            .into_iter()
            .filter_map(|(name, value)| value.map(|value| format!("{name}={}", segment(&value))))
            .collect();
        if query.is_empty() {
            return PATH_LIBRARY_SEARCH.to_owned();
        }
        format!("{PATH_LIBRARY_SEARCH}?{}", query.join("&"))
    }
}

impl Rendition {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Thumbnail => "thumbnail",
            Self::Preview => "preview",
            Self::Original => "original",
            Self::Playback => "playback",
            Self::Live => "live",
            Self::Other(raw) => raw,
        }
    }
}
