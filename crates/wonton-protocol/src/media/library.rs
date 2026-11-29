//! 相册浏览（ADR-0113 第 9 节）：提供方按 `library` 操作给时间线、相册、搜索和字节，核心原样转发，
//! 客户端核据此出原生相册页。
//!
//! 这里是核心与提供方之间、核心与客户端核之间同一份线上的形状（核心只转发，不改写），不过壳；
//! 壳看的视图由客户端核另出。服务端发来的取值枚举认不出时落 `Other`；[`LibraryAction`] 是提供方要
//! 执行的动作，认不得就没法执行，报错（同 [`super::QueueOp`]）。
//!
//! 失败一律回 [`super::MediaFailure`] 信封，码按 ADR-0113 第 9 节的表：请求本身不合法才是 `protocol`；
//! 这个人看不到或改不了某一条是 `permission_denied`，条目不在了是 `media_gone`，上游把这两种说成 400 的，
//! 提供方也要照这样归类。写操作逐条判断，做不了的那几条进 [`LibraryActionResult::failed`]，不连累整批。

/// 写操作、它的种类和结果。
mod actions;
/// 时间线、条目、相册、人物等线上的结构体。
mod assets;
/// 各路径的常量和拼接。
mod paths;
/// 搜索查询串和取哪一档字节。
mod query;
#[cfg(test)]
mod tests;

pub use actions::{
    ActionFailure, LibraryAction, LibraryActionKind, LibraryActionResult, LibraryFeatures,
};
pub use assets::{
    Album, AlbumOwner, AlbumPage, Albums, AssetPage, GeoPoint, People, PersonEntry, PersonRef,
    PhotoAsset, PhotoDetail, Timeline, TimelineBucket,
};
pub use paths::{
    PATH_LIBRARY, PATH_LIBRARY_ACTIONS, PATH_LIBRARY_ALBUMS, PATH_LIBRARY_PEOPLE,
    PATH_LIBRARY_SEARCH, PATH_LIBRARY_TIMELINE, album_path, library_content_path,
    library_item_path, person_thumbnail_path, timeline_bucket_path,
};
pub use query::{Rendition, SearchQuery};
