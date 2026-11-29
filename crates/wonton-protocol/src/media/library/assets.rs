use serde::{Deserialize, Serialize};

use super::super::{MediaKind, Timestamp};

/// 时间线的一个月。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TimelineBucket {
    /// `YYYY-MM`
    pub month: String,
    pub count: u32,
}

/// `GET /library/timeline` 的回包。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Timeline {
    pub buckets: Vec<TimelineBucket>,
}

/// 网格里的一格：画网格、排版、角标要的字段都在这里，详情另取。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PhotoAsset {
    pub id: String,
    /// `photo` 或 `video`
    pub kind: MediaKind,
    pub taken_at: Timestamp,
    /// 宽比高（已按方向转正）；没有就空着，壳按正方形排
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect: Option<f64>,
    /// 视频的时长；实况照片的动态部分不算
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// 实况/动态照片：动态部分按 [`super::Rendition::Live`] 取
    #[serde(default)]
    pub live: bool,
    #[serde(default)]
    pub favorite: bool,
    /// 不是本人的条目（家人共享给他的、共享相册里别人加的）写主人的本机用户名；本人的为空
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// 原图解码前的占位图（ThumbHash 的 base64）；没有就空着，壳画纯色
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbhash: Option<String>,
}

/// 一页条目；`cursor` 为空就是最后一页，同一组查询参数下稳定。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct AssetPage {
    pub assets: Vec<PhotoAsset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// 大图页的详情。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PhotoDetail {
    pub asset: PhotoAsset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<String>,
    /// 城市、地区、国家里有的，按小到大
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub place: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<GeoPoint>,
    /// 认出的、有名字的人
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<PersonRef>,
}

/// 经纬度（WGS84）。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct GeoPoint {
    pub lat: f64,
    pub lon: f64,
}

/// 照片里认出的一个人（提供方的人物，不是本机家人）。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PersonRef {
    pub id: String,
    pub name: String,
}

/// `GET /library/people` 的回包；只列有名字的，头像按 [`super::person_thumbnail_path`] 取。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct People {
    pub people: Vec<PersonEntry>,
}

/// 人物列表的一项。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PersonEntry {
    pub id: String,
    pub name: String,
}

/// 相册是谁的。家庭账号是共享相册的库主（ADR-0113 第 6 节），壳单列“家庭相册”；哪个上游账号算家庭账号
/// 由提供方的配置定，没配就不会出现 `Household`。
#[derive(Debug, Clone, PartialEq)]
pub enum AlbumOwner {
    Me,
    Household,
    /// 别的家人，值是本机用户名
    Person(String),
    /// 新版本新加的归属，原值在里。
    Other(String),
}

impl Serialize for AlbumOwner {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Me => serializer.serialize_str("me"),
            Self::Household => serializer.serialize_str("household"),
            Self::Person(name) => serializer.serialize_str(&format!("person:{name}")),
            Self::Other(raw) => serializer.serialize_str(raw),
        }
    }
}

impl<'de> Deserialize<'de> for AlbumOwner {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(match raw.as_str() {
            "me" => Self::Me,
            "household" => Self::Household,
            _ => match raw.strip_prefix("person:") {
                Some(name) if !name.is_empty() => Self::Person(name.to_owned()),
                _ => Self::Other(raw),
            },
        })
    }
}

/// 一个相册。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub count: u32,
    pub owner: AlbumOwner,
    /// 共享给了别人（我建的）或别人共享给我（别人建的）
    pub shared: bool,
    /// 封面那一条的 id
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// 除库主外能看这个相册的本机用户名；可能含正在看的这个人
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<Timestamp>,
}

/// `GET /library/albums` 的回包。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Albums {
    pub albums: Vec<Album>,
}

/// `GET /library/albums/{id}` 的回包：相册本身加一页条目。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct AlbumPage {
    pub album: Album,
    #[serde(flatten)]
    pub page: AssetPage,
}
