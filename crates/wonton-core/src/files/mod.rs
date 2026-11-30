//! 文件服务（ADR-0020）：每个文件一个不可猜的编号，指向共享文件夹里的原文件、插件的资源或设备上传的文件，都不复制。
//!
//! 这里只管编号、访问范围和字节从哪来；HTTP 接口在 `gateway::files`，Bot 的工具在 MCP 总线上（登记和核对在 [`bot`]），都只经这里
//! 碰文件。
//!
//! | 访问者 | 不在范围里 | 编号过期 |
//! | --- | --- | --- |
//! | 主人、分享进的那个房间当前的成员（已配对的设备） | `not_shared` | `file_unknown` |
//! | Bot | `file_unknown` | `file_expired` |
//!
//! 房间成员每次访问都向 Matrix 核对；核对不到时回 `service_unavailable`，不按没权限算。

mod access;
mod audit;
mod bot;
pub mod content;
mod download;
mod error;
mod host;
mod ids;
mod lifecycle;
mod limits;
mod operations;
mod private;
pub mod record;
pub mod resource;
mod saving;
pub mod share_fs;
mod slots;
mod thumbnails;
mod types;
pub mod uploads;
mod view;

#[cfg(test)]
use crate::plugin::image_worker::ImageWorker;
#[cfg(test)]
use limits::THUMBNAIL_READ_TIMEOUT;
#[cfg(test)]
use share_fs::TRANSFERS;
#[cfg(test)]
use thumbnails::{MAX_THUMBNAIL_DECODES, MAX_THUMBNAIL_READS};

use wonton_protocol::FileFailure;

use error::share_failure;
use ids::new_id;
use record::RegistryError;
use thumbnails::Scale;

pub use audit::{DELETED_UNSYNCED, FileEvent};
pub use download::Content;
pub use error::{Failure, OpenError};
pub use host::{CoreHost, FileHost};
pub use ids::{device_label, new_upload_id};
pub use lifecycle::Files;
pub use limits::{MAX_RESOURCE_BYTES, MAX_TEXT_PREVIEW_BYTES};
pub use types::{BotRef, FilesConfig};
pub use view::{PdfText, TextHead, VideoMeta};

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_sources;
#[cfg(test)]
mod thumbnail_tests;
