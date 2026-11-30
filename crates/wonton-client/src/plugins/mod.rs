//! 插件页面的状态（ADR-0017 的“客户端核心”）：已安装的插件、商店、取列表及启动的问题，以及安装、升级、卸载的进展。文字由
//! 家里的服务器按主人的语言挑好，这里原样放进 ViewModel。

pub(crate) mod api;
mod audience;
mod cache;
pub(crate) mod capabilities;
pub(crate) mod cards;
mod connection;
mod core_upgrade;
mod derived;
mod detail;
mod egress;
mod identity;
mod installed;
mod link;
mod me;
mod media;
mod now;
mod owner_secrets;
mod polling;
mod ports;
mod refresh;
mod registry_mirror;
mod settings;
mod shared_bots;
mod sharing;
mod start;
pub(crate) mod store_api;
mod store_load;
mod support;
mod takeover;
mod tasks;
mod together;
mod tool_policy;

pub(crate) use link::Listing;
pub(crate) use link::PluginsLink;
pub(crate) use polling::POLL_INTERVAL;
pub(crate) use support::lock;
