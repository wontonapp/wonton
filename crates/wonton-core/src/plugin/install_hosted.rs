//! 不起容器的两种形态的装、升、卸和恢复（ADR-0080）：`static_web` 把文件放进托管目录、交给提供方；
//! `link` 只存一条记录。两种都不经渲染和部署，所以和容器插件分开走。
//!
//! 提供方和状态的查询在 `providers`，托管目录在 `dirs`，写入步骤在 `publish`，装和升在 `install`，
//! 启动恢复在 `restore`；这里只留对外类型与 re-export。

mod dirs;
mod install;
mod providers;
mod publish;
mod restore;

use super::manifest::PluginId;

use super::upstreams::Endpoint;

/// 托管插件的提供方现在的样子。
pub(crate) struct Provider {
    pub id: PluginId,
    pub title: String,
    /// 运行中时网关转发的地址；没在运行或容器没有地址时为空。
    pub endpoint: Option<Endpoint>,
}

pub(super) use providers::{effective_status, hosted_capability, is_containerless, provider_in};
