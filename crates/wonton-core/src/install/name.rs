//! Matrix 的服务器名：记下的优先，指定时校验，都没有就随机生成。

use std::fs;
use std::path::Path;

use anyhow::{Context, bail};

use super::Report;
use super::files::write_private;

/// 记下的服务器名优先。没记下而已有 Tuwunel 的配置，是记录之前装的服务器：Tuwunel 的数据库里全是那个名字，照旧用它，
/// 换名字要重装 Matrix 的数据。都没有时用指定的，没指定就随机生成。
pub(super) fn server_name(
    secrets: &Path,
    tuwenel: &Path,
    requested: Option<&str>,
    report: &mut Report,
) -> anyhow::Result<String> {
    let record = secrets.join("matrix-server-name");
    let existing = match fs::read_to_string(&record) {
        Ok(text) => {
            report.kept.push(record.clone());
            Some(text.trim().to_owned())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match read_server_name(tuwenel)? {
            Some(name) => Some(name),
            // 这份 PR 之前装在 `secrets/tuwunel.toml`，升级时照旧认它。
            None => read_server_name(&secrets.join("tuwunel.toml"))?,
        },
        Err(e) => return Err(e).with_context(|| format!("读取 {}", record.display())),
    };
    let name = match (existing, requested) {
        (Some(existing), Some(requested)) if existing != requested => bail!(
            "已有的 Matrix 服务器名是 {existing}，不能改成 {requested}：账号的用户 ID 都带着它"
        ),
        (Some(existing), _) => existing,
        (None, Some(requested)) => requested.to_owned(),
        (None, None) => random_server_name(),
    };
    validate_server_name(&name)
        .with_context(|| format!("{} 里的服务器名不对", record.display()))?;
    if !record.exists() {
        write_private(&record, &format!("{name}\n"))?;
        report.created.push(record);
    }
    Ok(name)
}

/// 120 位随机数的小写 base32 加 `.wonton.internal`：每台不一样，不带主人的任何信息，也不是隧道的 endpoint ID，
/// 换隧道密钥不牵连它。`.internal` 是 ICANN 留给私用的顶级域，不会被公网注册。
fn random_server_name() -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut bytes = [0u8; 15];
    getrandom::fill(&mut bytes).expect("操作系统随机数源不可用");
    let bits = bytes.iter().fold(0u128, |acc, b| acc << 8 | u128::from(*b));
    let label: String = (0..24)
        .rev()
        .map(|i| char::from(ALPHABET[(bits >> (i * 5)) as usize & 31]))
        .collect();
    format!("{label}.wonton.internal")
}

/// 和核心的 `WONTON_BASE_DOMAIN` 一样的规则：小写字母、数字和连字符组成的点分标签。
pub(crate) fn validate_server_name(name: &str) -> anyhow::Result<()> {
    let valid = !name.is_empty()
        && name.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        });
    if !valid {
        bail!("Matrix 服务器名 {name} 不合法：只能用小写字母、数字、连字符和点");
    }
    Ok(())
}

fn read_server_name(path: &Path) -> anyhow::Result<Option<String>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("读取 {}", path.display())),
    };
    Ok(text.lines().find_map(|line| {
        line.strip_prefix("server_name = \"")
            .and_then(|rest| rest.strip_suffix('"'))
            .map(str::to_owned)
    }))
}
