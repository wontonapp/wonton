use super::super::provider::segment;
use super::Rendition;

/// 相册浏览各路径的前缀；提供方的路径和核心给客户端的 `/_wonton/api/media/library/…` 后半段相同。
/// `GET` 它本身回 [`super::LibraryFeatures`]：这个提供方接哪些写操作。
pub const PATH_LIBRARY: &str = "/library";

/// `GET`：按月分桶的时间线，新的在前。
pub const PATH_LIBRARY_TIMELINE: &str = "/library/timeline";
/// `GET`：相册列表。
pub const PATH_LIBRARY_ALBUMS: &str = "/library/albums";
/// `GET`：搜索，查询串见 [`super::SearchQuery`]。
pub const PATH_LIBRARY_SEARCH: &str = "/library/search";
/// `GET`：人物列表（搜索页按人筛）。
pub const PATH_LIBRARY_PEOPLE: &str = "/library/people";
/// `POST`：用户在原生页上的写操作，体是 [`super::LibraryAction`]。
pub const PATH_LIBRARY_ACTIONS: &str = "/library/actions";

/// 一个月的条目：`month` 是 `YYYY-MM`（按拍摄时间、提供方所在时区）。
pub fn timeline_bucket_path(month: &str) -> String {
    format!("{PATH_LIBRARY_TIMELINE}/{}", segment(month))
}

/// 一个相册和它的条目。
pub fn album_path(id: &str) -> String {
    format!("{PATH_LIBRARY_ALBUMS}/{}", segment(id))
}

/// 一条的详情（EXIF、地点、人物）。
pub fn library_item_path(id: &str) -> String {
    format!("{PATH_LIBRARY}/items/{}", segment(id))
}

/// 一个人物的头像（提供方裁好的脸）。
pub fn person_thumbnail_path(id: &str) -> String {
    format!("{PATH_LIBRARY_PEOPLE}/{}/thumbnail", segment(id))
}

/// 一条的字节，`Range` 原样过。条件请求命中回 304、`Range` 越界回 416，都不是失败。
pub fn library_content_path(id: &str, rendition: &Rendition) -> String {
    format!(
        "{}/content?rendition={}",
        library_item_path(id),
        segment(rendition.as_str())
    )
}
