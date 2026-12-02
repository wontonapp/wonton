//! 扫码配对：主人的设备码直接登记；成员邀请码先提交加入请求，管理员批准后才允许隧道连接（ADR-0088）。

mod codes;
mod handler;
mod member_code;
mod qr;
mod response;
mod setup;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use wonton_tunnel::pair::PairingSecret;

use crate::device::Devices;
use crate::friends::Friends;
use crate::members::Members;
use crate::plugin::languages::Languages;
use crate::roles::Roles;

use codes::Entry;

pub use qr::terminal_qr;

/// 每次发拒绝文案时问一句主人的语言（配对走 QUIC 协议没有请求头，按 ADR-0043 用主人最近的语言）。
pub type OwnerLanguages = Arc<dyn Fn() -> Languages + Send + Sync>;

/// 码的有效期。
pub const CODE_TTL: Duration = Duration::from_secs(600);

/// 码给谁用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeKind {
    /// 状态页和安装终端上给第一台设备用的码。服务器上已经有设备时作废，局域网里的其他人拿它配不上。
    First,
    /// 主人发的码（管理 API、服务器上的命令），有没有设备都能用。
    Invite,
}

/// 发出去的码。
#[derive(Debug, Clone)]
pub struct IssuedCode {
    pub secret: PairingSecret,
    /// 还有多久过期。
    pub expires_in: Duration,
}

/// 发码、验码，配对成功时登记设备。主人的码只在内存里，核心重启后全部作废；归家人的码在家人记录里，重启后还在。
pub struct Pairing {
    devices: Arc<Devices>,
    members: Arc<Members>,
    owner_languages: OwnerLanguages,
    roles: RwLock<Option<Arc<Roles>>>,
    friends: RwLock<Option<Arc<Friends>>>,
    ttl: Duration,
    codes: Mutex<HashMap<String, Entry>>,
}

/// 不打印码表：表的键就是密钥。
impl std::fmt::Debug for Pairing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pairing")
            .field("ttl", &self.ttl)
            .finish_non_exhaustive()
    }
}
