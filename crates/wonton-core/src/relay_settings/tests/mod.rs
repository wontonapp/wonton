//! 中继表设置的行为：三层合并、主人层解析、存表、端点的当场应用和回滚、n0 兜底、子路径地址。

mod common;
use super::*;
use common::*;

/// 保存当场换掉 endpoint 的中继：删掉的档真的撤掉，endpoint 不可用时报错并留着旧表。
mod apply;
/// 三层合并和 `WONTON_RELAYS` 锁定：主人层盖过内置，锁定时不读文件。
mod merge;
/// n0 兜底：删掉的项不复活，没有主人配置时表就是整组 n0，关掉再打开整组回来。
mod n0;
/// `WONTON_RELAYS` 的解析：`no-n0`、`n0`、删除标记和空值。
mod owner_layer;
/// 设置文件权限：组可读时提示，保存后变 0600 就不再提示。
mod permissions;
/// 写文件失败：报 Store，并把 endpoint 换回旧表。
mod rollback;
/// 存表：写文件、回读、校验，没有文件时只留在内存。
mod save;
/// 子路径地址的规范化：删除标记不写尾斜杠，重复报错用规范地址。
mod subpaths;
