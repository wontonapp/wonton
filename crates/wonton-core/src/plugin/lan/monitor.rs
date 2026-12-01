//! 地址变了自动跟上（ADR-0019）：检测一次，发布的地址和选出的不一样时，按安装记录重新渲染，重建开端口或插值用到
//! 地址的容器（数据不动），再核对整个插件；选不出地址时把插件标为异常，端口不改开到别的地址上。
//!
//! 重建按记录重新渲染，要的东西都得在核心里存着：生成的密钥、OIDC 客户端密钥、模型网关凭据都在；Bot 的访问令牌
//! 不在，所以 `network.lan` 不能和 `matrix.bot` 一起申请（[`super::validate`]）。
//!
//! 类型留在本文件；当场检测、整个检测流程、让插件跟上、端口核对、重建、上下文、入口和定时任务各是一个子模块。

use std::time::Duration;

use super::select::{Host, Plan, Problem};

/// 多久检测一次。地址很少变，DHCP 换了地址最多这么久跟上。
pub const INTERVAL: Duration = Duration::from_secs(5 * 60);

/// 一次检测的结果。
pub struct Detected {
    /// 检测宿主的网卡失败时的原因。用 `WONTON_LAN_ADDRESSES` 或宣告地址时照样用那些地址。
    pub failure: Option<String>,
    pub host: Host,
    /// 端口开在哪、告诉手机去哪，或者选不出的原因。
    pub result: Result<Plan, Problem>,
}

mod context;
mod detect;
mod follow;
mod pass;
mod published;
mod rebuild;
mod watch;
