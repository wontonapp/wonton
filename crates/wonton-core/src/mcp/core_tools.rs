//! 核心自己的工具（插件规范的“工具与 MCP 总线”）：列出插件、在官方索引里找插件、安装和卸载、帮助文档，文件工具在
//! [`file_tools`](super::file_tools)，存文件在 [`save_tools`](super::save_tools)，Bot 自己的资料工具在 [`profile_tools`](super::profile_tools)（ADR-0044），Agent 写插件用的只读工具
//! （说明、校验、状态，ADR-0033）在 [`authoring_tools`](super::authoring_tools)。安装和卸载要主人确认，高权限也一样，主人点了就装（ADR-0033）。Bot 经 `id` 只能装官方
//! 索引里的插件。
//!
//! 工具名和参数表在 [`definitions`](mod@definitions)，分发在 [`call`](mod@call)；读索引和搜索在 [`catalog`]，
//! 安装前检查在 [`install`]，可选权限在 [`permission`]，卸载在 [`uninstall`]。

mod args;
mod call;
mod catalog;
mod definitions;
mod help;
mod install;
mod list;
mod permission;
mod uninstall;

pub use call::call;
pub(super) use call::success;
pub use definitions::definitions;
pub(super) use definitions::{HELP, SEARCH, tool};
pub(super) use install::installable;
