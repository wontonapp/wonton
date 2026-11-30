//! 一次性配对密钥：十六进制小写的 [`SECRET_LEN`] 字节，`Debug` 不打印原文。

use std::fmt;

use serde::{Deserialize, Serialize};

/// 配对密钥的字节数。128 位随机数猜不中，服务端不用为它限速。
pub const SECRET_LEN: usize = 16;

/// 配对密钥：[`SECRET_LEN`] 字节，十六进制小写。`Debug` 不打印原文。
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PairingSecret(String);

impl PairingSecret {
    /// 用给定的随机字节组成密钥。
    pub fn from_bytes(bytes: [u8; SECRET_LEN]) -> Self {
        Self(bytes.iter().map(|b| format!("{b:02x}")).collect())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    /// 从二维码或请求里的十六进制文字读回密钥，格式不对时为空。
    pub fn from_hex(text: &str) -> Option<Self> {
        let valid = text.len() == SECRET_LEN * 2
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        valid.then(|| Self(text.to_owned()))
    }
}

impl fmt::Debug for PairingSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}
