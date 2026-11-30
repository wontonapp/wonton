//! 上传的压缩包（ADR-0031）：tar、tar.gz 和 zip，按内容认格式。只解压 compose 和它引用的文件，别的文件再大也不碰，
//! 所以直接压缩整个仓库也能装。什么都不写进文件系统，压缩包里的路径和链接碰不到宿主。
//!
//! 类型留在本文件；认格式、打开、列项、找根和读文件各是一个子模块。

use open::Format;

pub use detect::{MAX_ARCHIVE_BYTES, is_archive};

/// 打开的压缩包。tar.gz 已经解开成 tar。
pub struct Archive {
    format: Format,
}

mod detect;
mod entries;
mod open;
mod read;
mod root;

#[cfg(test)]
mod tests;
