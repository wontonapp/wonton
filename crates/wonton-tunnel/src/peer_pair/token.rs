//! 出码方的请求令牌：十六进制小写，`Debug` 不打印原文。

use std::fmt;

use serde::{Deserialize, Serialize};

use super::TOKEN_LEN;

/// 出码方的请求令牌：[`TOKEN_LEN`] 字节，十六进制小写。`Debug` 不打印原文。
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PeerPairToken(String);

impl PeerPairToken {
    /// 用给定的随机字节组成令牌。
    pub fn from_bytes(bytes: [u8; TOKEN_LEN]) -> Self {
        Self(bytes.iter().map(|b| format!("{b:02x}")).collect())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    /// 从二维码或请求里的十六进制文字读回令牌，格式不对时为空。
    pub fn from_hex(text: &str) -> Option<Self> {
        let valid = text.len() == TOKEN_LEN * 2
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        valid.then(|| Self(text.to_owned()))
    }
}

impl fmt::Debug for PeerPairToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}
