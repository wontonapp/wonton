use axum::extract::Request;
use hyper::header::AUTHORIZATION;
use sha2::{Digest, Sha256};

/// 访问令牌认得的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Identity {
    /// Tuwunel 说这是某个用户。
    Bot(String),
    /// Tuwunel 说令牌不认（401、403）：吊销、轮换过了，或账号被停用，重试也没用。
    Unknown,
    /// 问不到 Tuwunel（连不上、5xx、核心还没接上 Matrix）。
    Unavailable,
}

pub(super) struct CachedUser {
    pub(super) user_id: String,
    pub(super) last_used: u64,
}

pub(super) fn bearer(req: &Request) -> Option<String> {
    let token = req.headers().get(AUTHORIZATION)?.to_str().ok()?;
    token
        .strip_prefix("Bearer ")
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
}

pub(crate) fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

pub(super) fn hex(hash: &[u8; 32]) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}
