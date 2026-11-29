use std::collections::HashSet;

use crate::inbox::MAX_INBOX_NETWORK_DOMAINS;

use super::error::{InboxInvalid, Invalid, many};

pub(super) fn validate_resource_uri(uri: &str) -> Result<(), InboxInvalid> {
    if !uri.starts_with(crate::inbox::INBOX_RESOURCE_SCHEME)
        || uri.len() <= crate::inbox::INBOX_RESOURCE_SCHEME.len()
    {
        return Err(Invalid::field("payload.resource_uri", "必须是 ui:// 资源"));
    }
    Ok(())
}

/// 校验并原样返回网络名单：只收 `https://`、`wss://`，可带一个 `*.` 子域通配，不写路径。
pub fn validate_network_domains(domains: &[String]) -> Result<(), InboxInvalid> {
    many(
        "payload.network_domains",
        domains.len(),
        MAX_INBOX_NETWORK_DOMAINS,
    )?;
    let mut seen = HashSet::new();
    for domain in domains {
        let normalized =
            normalize_network_domain(domain).map_err(|reason| InboxInvalid::Invalid {
                field: "payload.network_domains".to_owned(),
                value: domain.clone(),
                reason,
            })?;
        if !seen.insert(normalized) {
            return Err(InboxInvalid::Duplicate {
                field: "payload.network_domains".to_owned(),
                id: domain.clone(),
            });
        }
    }
    Ok(())
}

/// 把一个网络名单写法规范化成 `scheme://host[:port]`，非法时给原因。
pub fn normalize_network_domain(raw: &str) -> Result<String, String> {
    let (scheme, rest) = raw
        .split_once("://")
        .ok_or_else(|| "要有 https:// 或 wss://".to_owned())?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "wss" {
        return Err("只收 https:// 和 wss://".to_owned());
    }
    if rest.is_empty() || rest.contains(['/', '?', '#', '@']) {
        return Err("只写主机名和可选的端口，不写路径".to_owned());
    }
    let (host, port) = match rest.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (rest, None),
    };
    if let Some(port) = port
        && (port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()))
    {
        return Err("端口只能是数字".to_owned());
    }
    let host = host.to_ascii_lowercase();
    let bare = host.strip_prefix("*.").unwrap_or(&host);
    if bare.is_empty() || !bare.contains('.') {
        return Err("主机名要带点".to_owned());
    }
    if !bare.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    }) {
        return Err("主机名不合法".to_owned());
    }
    if host.contains("*.") && !host.starts_with("*.") {
        return Err("通配只能整个最左边一段".to_owned());
    }
    Ok(match port {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    })
}

/// 链接只收 `https:`、`http:`、`wonton:`。
pub fn validate_link(link: &str) -> Result<(), InboxInvalid> {
    let Some((scheme, rest)) = link.split_once(':') else {
        return Err(Invalid::field(
            "payload.link",
            "要带 https:、http: 或 wonton:",
        ));
    };
    if !matches!(scheme, "https" | "http" | "wonton") || rest.is_empty() {
        return Err(Invalid::field(
            "payload.link",
            "只收 https:、http:、wonton:",
        ));
    }
    Ok(())
}
