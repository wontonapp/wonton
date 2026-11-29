use sha2::{Digest, Sha256};
use wonton_protocol::{MEMBER_PAIRING_CODE_TTL_SECS, MemberStatus};
use wonton_tunnel::pair::{PairingSecret, SECRET_LEN};

use super::{IssuedCode, Members, MembersError};

/// 码的密钥记成 SHA-256：`members.json` 里的码不能反推出来。
pub(super) fn code_hash(secret_hex: &str) -> String {
    let digest = Sha256::digest(secret_hex.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

impl Members {
    /// 主人给这个家人出码：一次一个，再出一个旧的作废。已移除的家人不再出码。
    /// 已经提交、还没处理的加入请求不走：它们留在待批准列表里，旧码只不能再发起新的加入。
    pub fn issue_pairing_code(&self, username: &str) -> Result<IssuedCode, MembersError> {
        let mut stored = self.lock();
        let mut next = stored.clone();
        let record = next
            .members
            .iter_mut()
            .find(|m| m.username == username)
            .ok_or_else(|| MembersError::NotFound(username.to_owned()))?;
        if record.status == MemberStatus::Removed {
            return Err(MembersError::Removed(username.to_owned()));
        }
        let mut bytes = [0u8; SECRET_LEN];
        getrandom::fill(&mut bytes).expect("系统随机数不可用");
        let secret = PairingSecret::from_bytes(bytes);
        let expires_at_ms = (self.now_ms)() + MEMBER_PAIRING_CODE_TTL_SECS * 1000;
        record.pairing_code_hash = Some(code_hash(secret.expose()));
        record.pairing_code_expires_at_ms = Some(expires_at_ms);
        self.commit(&mut stored, next)?;
        Ok(IssuedCode {
            secret,
            expires_at_ms,
        })
    }

    /// 作废这个家人的码，不出新的。
    pub fn void_pairing_code(&self, username: &str) -> Result<(), MembersError> {
        self.update(username, |record| {
            record.pairing_code_hash = None;
            record.pairing_code_expires_at_ms = None;
            Ok(())
        })?;
        Ok(())
    }
}
