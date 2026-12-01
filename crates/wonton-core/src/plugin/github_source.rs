//! 按来源取插件包（插件规范的“来源”）：`github:<owner>/<repo>[/<子目录>]`，可以带 `@<tag>` 或 `@<40 位提交号>`。先把来源
//! 解析成提交，再按提交取 `docker-compose.yml` 和它引用的文件，和上传的插件包走同一套解析和校验。插件包可以在仓库根目录，
//! 也可以在子目录里：文件路径相对插件包，摘要不随位置变化。
//!
//! 来源的写法和解析在 `parse`，来路在 `origin`，版本 tag 在 `release`，解析成提交在 `resolve`，取包在 `fetch`；
//! 这里只留对外类型与 re-export。

mod fetch;
mod origin;
mod parse;
mod release;
mod resolve;

pub use fetch::fetch;
pub use origin::{Origin, Trust};
pub use parse::{INDEX_SCHEME, SourceRef, Wanted};
pub use release::{latest, version_of};
pub(in crate::plugin) use resolve::github_error;
pub use resolve::resolve;
