//! `secrets/` 里的密钥：已有的照旧用，缺的建出来，不覆盖。

use std::fs;
use std::path::Path;

use anyhow::Context;
use aws_lc_rs::encoding::AsDer;
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::Report;
use super::files::write_private;
use crate::secret;

/// 读出或生成核心签发 Matrix 登录用的 Ed25519 私钥（PKCS#8 PEM），返回给 Tuwunel 验签的公钥（SPKI PEM）。
pub(super) fn matrix_key(path: &Path, report: &mut Report) -> anyhow::Result<String> {
    let pair = match fs::read_to_string(path) {
        Ok(pem) => {
            report.kept.push(path.to_owned());
            let der = pem_body(&pem).with_context(|| format!("{} 不是 PEM", path.display()))?;
            Ed25519KeyPair::from_pkcs8(&der)
                .map_err(|e| anyhow::anyhow!("{} 不是 Ed25519 私钥：{e}", path.display()))?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let pair = Ed25519KeyPair::generate()
                .map_err(|e| anyhow::anyhow!("生成 Ed25519 密钥失败：{e}"))?;
            let pkcs8 = pair
                .to_pkcs8()
                .map_err(|e| anyhow::anyhow!("导出 Ed25519 私钥失败：{e}"))?;
            write_private(path, &pem("PRIVATE KEY", pkcs8.as_ref()))?;
            report.created.push(path.to_owned());
            pair
        }
        Err(e) => return Err(e).with_context(|| format!("读取 {}", path.display())),
    };
    let public = pair
        .public_key()
        .as_der()
        .map_err(|e| anyhow::anyhow!("导出 Ed25519 公钥失败：{e}"))?;
    Ok(pem("PUBLIC KEY", public.as_ref()))
}

pub(super) fn kept_or_created(path: &Path, report: &mut Report) -> anyhow::Result<String> {
    let existed = path.exists();
    let value =
        secret::load_or_create(path).with_context(|| format!("读取或生成 {}", path.display()))?;
    if existed {
        report.kept.push(path.to_owned());
    } else {
        report.created.push(path.to_owned());
    }
    Ok(value)
}

fn pem(label: &str, der: &[u8]) -> String {
    let body = STANDARD.encode(der);
    let lines: Vec<&str> = body
        .as_bytes()
        .chunks(64)
        .map(|chunk| std::str::from_utf8(chunk).expect("base64 都是 ASCII"))
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

fn pem_body(text: &str) -> anyhow::Result<Vec<u8>> {
    let body: String = text
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    Ok(STANDARD.decode(body.trim())?)
}
