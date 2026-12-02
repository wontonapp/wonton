use std::collections::HashMap;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

use iroh::EndpointId;
use wonton_tunnel::pair::{PairingSecret, SECRET_LEN};

use super::{CodeKind, IssuedCode, Pairing};

/// 状态页上的首次配对码剩下不到这么久时换一个新的，免得主人扫到一个马上过期的码。
const REFRESH_BEFORE: Duration = Duration::from_secs(120);

/// 过期或用过的码再记这么久：设备拿旧码来时说得清是过期还是用过，而不是“没发过”。
const REMEMBER: Duration = Duration::from_secs(3600);

#[derive(Debug)]
pub(super) struct Entry {
    pub(super) kind: CodeKind,
    pub(super) expires_at: Instant,
    /// 用掉这个码的设备。同一台设备再发一次幂等地回 `Paired`：回应可能在慢中继上丢了，设备会拿同一个码重试。
    pub(super) used_by: Option<EndpointId>,
    /// 出码的人（ADR-0045）：主人的码为空，家人的设备出的码是这个家人的用户名，配上时设备登记在他名下。
    pub(super) user: Option<String>,
}

impl Pairing {
    /// 发一个新码。`user` 是出码的人：主人的码为空，家人经“添加设备”出的码是他自己（ADR-0045）。
    pub fn issue(&self, kind: CodeKind, user: Option<String>) -> IssuedCode {
        let mut codes = self.lock();
        prune(&mut codes);
        self.insert(&mut codes, kind, user)
    }

    /// 首次配对码：服务器上还没有设备时给一个还能用的码（没有、或者快过期时发新的），已经有设备时为空。状态页和
    /// 安装终端拿到的是同一个。
    pub fn first_code(&self) -> Option<IssuedCode> {
        let mut codes = self.lock();
        if !self.devices.is_empty() {
            return None;
        }
        prune(&mut codes);
        let now = Instant::now();
        let current = codes.iter().find(|(_, entry)| {
            entry.kind == CodeKind::First
                && entry.used_by.is_none()
                && entry.expires_at > now + REFRESH_BEFORE.min(self.ttl / 2)
        });
        if let Some((secret, entry)) = current {
            return Some(IssuedCode {
                secret: PairingSecret::from_hex(secret).expect("表里的密钥都是自己发的"),
                expires_in: entry.expires_at - now,
            });
        }
        Some(self.insert(&mut codes, CodeKind::First, None))
    }

    fn insert(
        &self,
        codes: &mut HashMap<String, Entry>,
        kind: CodeKind,
        user: Option<String>,
    ) -> IssuedCode {
        let mut bytes = [0u8; SECRET_LEN];
        getrandom::fill(&mut bytes).expect("系统随机数不可用");
        let secret = PairingSecret::from_bytes(bytes);
        codes.insert(
            secret.expose().to_owned(),
            Entry {
                kind,
                expires_at: Instant::now() + self.ttl,
                used_by: None,
                user,
            },
        );
        IssuedCode {
            secret,
            expires_in: self.ttl,
        }
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.codes.lock().expect("配对码表锁中毒")
    }
}

pub(super) fn prune(codes: &mut HashMap<String, Entry>) {
    let now = Instant::now();
    codes.retain(|_, entry| entry.expires_at + REMEMBER > now);
}
