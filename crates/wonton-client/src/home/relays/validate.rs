//! 地址和令牌的规整：地址要过核心 `Relay::validate` 的同一套检查。

use url::Url;
use wonton_protocol::{CoreError, SecretString};
use wonton_tunnel::relays::relay_from_item;

use super::invalid;

/// 地址要做核心 `Relay::validate` 的同一套检查：https、不带 userinfo；地址里的空白先去掉，
/// DNS 根点（FQDN 尾点）也去掉，和核心的 `canonical_url` 写成同一种，同一个地址在两边才相等。
pub(crate) fn validate_url(text: &str) -> Result<(String, Option<u16>), CoreError> {
    let text = text.trim();
    let mut url = Url::parse(text).map_err(|_| invalid("relays-invalid-url", text.to_owned()))?;
    if url.scheme() != "https" {
        return Err(invalid("relays-needs-https", text.to_owned()));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid("relays-has-userinfo", text.to_owned()));
    }
    if let Some(domain) = url.domain() {
        let host = domain.trim_end_matches('.');
        if !host.is_empty() && url.host_str() != Some(host) {
            let host = host.to_owned();
            url.set_host(Some(&host))
                .expect("stripping the DNS root dot keeps a valid host");
        }
    }
    let relay =
        relay_from_item(url.as_str(), 0).map_err(|reason| invalid("relays-invalid-url", reason))?;
    Ok((
        wonton_tunnel::relays::relay_url_text(&relay.url),
        relay.quic_port,
    ))
}

pub(crate) fn token_value(token: Option<SecretString>) -> Option<SecretString> {
    token.and_then(|token| {
        let token = token.expose().trim();
        (!token.is_empty()).then(|| SecretString::new(token))
    })
}
