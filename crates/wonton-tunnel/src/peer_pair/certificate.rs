//! 自签叶证书（ADR-0112）：DER 带指纹，配对时互换后对方钉住。

use std::fmt;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// 一台服务器的自签叶证书（ADR-0112）：配对时经已认证的通道互换，对方钉住。
///
/// DER 走 base64（标准字母表、带填充），`spki_sha256` 是证书公钥 SubjectPublicKeyInfo 的 SHA-256，
/// 十六进制小写。钉的是叶本身：CA 私钥漏了能签任意名字，叶不能。
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerCertificate {
    /// 整张证书的 DER，base64。
    pub der: String,
    /// `der` 里公钥的 SPKI SHA-256。
    pub spki_sha256: String,
}

impl PeerCertificate {
    /// 由证书 DER 造一条，SPKI 指纹现算。读不懂的 DER 当错报文给出原因。
    pub fn from_der(der: Vec<u8>) -> Result<Self, String> {
        let (_, parsed) = x509_parser::parse_x509_certificate(&der).map_err(|e| e.to_string())?;
        let spki_sha256 = hex(Sha256::digest(parsed.subject_pki.raw).as_slice());
        Ok(Self {
            der: STANDARD.encode(der),
            spki_sha256,
        })
    }

    /// 字段自洽：DER 读得懂，指纹确实等于它自己公钥的 SPKI SHA-256。
    pub fn validate(&self) -> bool {
        let Some((der, pinned)) = self.der_bytes().zip(self.spki_sha256_bytes()) else {
            return false;
        };
        let Ok((_, parsed)) = x509_parser::parse_x509_certificate(&der) else {
            return false;
        };
        Sha256::digest(parsed.subject_pki.raw).as_slice() == pinned
    }

    /// 解回证书的 DER。
    pub fn der_bytes(&self) -> Option<Vec<u8>> {
        STANDARD.decode(&self.der).ok()
    }

    /// 指纹按 32 字节取，交给握手侧和对方的 SPKI 比。
    pub fn spki_sha256_bytes(&self) -> Option<[u8; 32]> {
        let text = self.spki_sha256.as_bytes();
        if text.len() != 64 {
            return None;
        }
        let mut out = [0; 32];
        for (slot, pair) in out.iter_mut().zip(text.chunks(2)) {
            *slot = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
        }
        Some(out)
    }
}

impl fmt::Debug for PeerCertificate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PeerCertificate")
            .field("spki_sha256", &self.spki_sha256)
            .field("der_len", &self.der.len())
            .finish()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
