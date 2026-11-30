//! compose 时长和字节数的解析。

use std::time::Duration;

use super::super::languages::Languages;
use super::Scalar;
use crate::l10n::text;

/// 解析 compose 时长：`1h30m`、`10s`、`500ms`、`1m30.5s`。
pub fn parse_duration(raw: &str, langs: &Languages) -> Result<Duration, String> {
    let bad = || {
        text(
            langs,
            "plugin-install-compose-duration-invalid",
            &[("text", raw.into())],
        )
    };
    let mut total = 0f64;
    let mut rest = raw.trim();
    if rest.is_empty() {
        return Err(bad());
    }
    while !rest.is_empty() {
        let num_len = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .ok_or_else(bad)?;
        let number: f64 = rest[..num_len].parse().map_err(|_| bad())?;
        rest = &rest[num_len..];
        let unit_len = rest
            .find(|c: char| c.is_ascii_digit() || c == '.')
            .unwrap_or(rest.len());
        let factor = match &rest[..unit_len] {
            "h" => 3600.0,
            "m" => 60.0,
            "s" => 1.0,
            "ms" => 1e-3,
            "us" | "µs" => 1e-6,
            "ns" => 1e-9,
            _ => return Err(bad()),
        };
        total += number * factor;
        rest = &rest[unit_len..];
    }
    Ok(Duration::from_secs_f64(total))
}

/// 解析 compose 字节数：`64m`、`1g`、`512kb`、`1024`。
pub fn parse_bytes(value: &Scalar, langs: &Languages) -> Result<i64, String> {
    let raw = value.as_string().to_ascii_lowercase();
    let bad = || {
        text(
            langs,
            "plugin-install-compose-bytes-invalid",
            &[("text", raw.clone().into())],
        )
    };
    let split = raw.find(|c: char| !c.is_ascii_digit()).unwrap_or(raw.len());
    let number: i64 = raw[..split].parse().map_err(|_| bad())?;
    let factor: i64 = match &raw[split..] {
        "" | "b" => 1,
        "k" | "kb" => 1 << 10,
        "m" | "mb" => 1 << 20,
        "g" | "gb" => 1 << 30,
        _ => return Err(bad()),
    };
    number.checked_mul(factor).ok_or_else(bad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::languages::Languages;

    fn langs() -> Languages {
        Languages::default()
    }

    #[test]
    fn durations_and_sizes() {
        let langs = langs();
        assert_eq!(
            parse_duration("1m30s", &langs).unwrap(),
            Duration::from_secs(90)
        );
        assert_eq!(
            parse_duration("500ms", &langs).unwrap(),
            Duration::from_millis(500)
        );
        assert_eq!(
            parse_duration("1h", &langs).unwrap(),
            Duration::from_secs(3600)
        );
        for bad in ["", "10", "5x", "s"] {
            assert!(parse_duration(bad, &langs).is_err(), "{bad}");
        }
        assert_eq!(
            parse_bytes(&Scalar::Str("64m".into()), &langs).unwrap(),
            64 << 20
        );
        assert_eq!(parse_bytes(&Scalar::Int(1024), &langs).unwrap(), 1024);
        assert!(parse_bytes(&Scalar::Str("1t".into()), &langs).is_err());
    }
}
