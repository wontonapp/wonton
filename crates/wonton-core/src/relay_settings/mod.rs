//! 中继表设置（ADR-0048）：内置默认、签名的列表、主人配置三层合并，主人能在 App 里改，改完当场换掉
//! endpoint 的中继。
//!
//! 优先级从低到高：编译进核心的内置默认（`WONTON_BUILTIN_RELAYS`，部署时经构建参数给）→ 签名的
//! 列表（`WONTON_RELAY_LIST_URL`，验签不过就不用，只留一条提示）→ 主人配置。同一地址后面的层盖过
//! 前面的层；`!URL` 是删除标记。
//!
//! 主人配置两个来源：`WONTON_RELAYS` 环境变量设了就只认它、设置页只读（部署方固定）；没设就读数据
//! 目录里的 `relays.json`（`WONTON_RELAYS_FILE` 指定，`none` 关掉），设置页写它。
//!
//! 内置的 n0 公共中继默认总在最后一档兜底（ADR-0048）；主人配置写 `no-n0`（环境变量）或
//! `"n0": false`（文件）就去掉。
//!
//! 换表当场生效：旧表和新表出现过的地址全部撤出 map，只放新表最优先一档，回退任务换表从头算。
//! 地址或令牌变了靠先删再插让 iroh 重新握手（iroh#4642：换掉已有的项不会重连）。

mod file;
mod merge;
mod owner;
mod settings;
mod signed;
mod startup;
mod view;

pub use owner::OwnerLayer;
pub use settings::{LoadError, RelaySettings, SaveError};
pub use startup::Startup;

// `tests.rs` 用 `super::*` 取这些名字。
#[cfg(test)]
#[allow(unused_imports)]
use iroh::RelayUrl;
#[cfg(test)]
#[allow(unused_imports)]
use std::sync::Arc;
#[cfg(test)]
#[allow(unused_imports)]
use wonton_protocol::{RelaySettingUpdate, RelaySettingsUpdate, RelaySource, SecretString};
#[cfg(test)]
#[allow(unused_imports)]
use wonton_tunnel::relays::{Relay, RelayTable, n0_relays};

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
