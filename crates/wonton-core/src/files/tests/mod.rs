//! 文件服务的行为：访问范围、Bot 的编号、原文件被改或被删。

use super::record;
use super::share_fs;
use super::{DELETED_UNSYNCED, MAX_RESOURCE_BYTES, TRANSFERS};

pub(super) mod common;
mod deleting;
mod names;
mod opening;
mod records;
mod registration;
mod resources;
mod scope;
