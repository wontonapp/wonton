//! 能力依赖的安装与卸载：按真实管理器操作断言容器变量、路由和资源副作用。
//!
//! 各行为分在同名子模块，共用的夹具在 `common`。

#[path = "capability_deps_install/common.rs"]
mod common;
pub(super) use common::*;

/// 缺少必需能力时拒绝安装，不留容器、写入和安装目录。
#[path = "capability_deps_install/install_refusal.rs"]
mod install_refusal;

/// 提供方发放使用方密钥；有人在用时卸不掉，被拦下的卸载保留已发密钥。
#[path = "capability_deps_install/credentials.rs"]
mod credentials;

/// 卸掉默认提供方后，必需的使用方改连替代提供方。
#[path = "capability_deps_install/reroute.rs"]
mod reroute;

/// 主人改默认只牵动跟随者，不覆盖使用方显式选择的提供方。
#[path = "capability_deps_install/default_choice.rs"]
mod default_choice;

/// 高权限提供方：无关卸载不补发授权，换提供方要确认，重装不继承授权。
#[path = "capability_deps_install/high_privilege.rs"]
mod high_privilege;

/// `models` 权限继续走专用链路，能力使用方迁移不影响它。
#[path = "capability_deps_install/models_permission.rs"]
mod models_permission;

/// 既提供也使用同一能力的插件不连自己；唯一的外部提供方被要求时卸不掉。
#[path = "capability_deps_install/self_providing.rs"]
mod self_providing;
