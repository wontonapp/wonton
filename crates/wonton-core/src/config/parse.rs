use std::net::IpAddr;
use std::path::PathBuf;
use std::time::Duration;

use url::Url;

use crate::gateway::people_limits::PeopleLimits;
use crate::gateway::send_limits::SendLimits;
use crate::plugin::egress::address::ProxyAddress;
use crate::plugin::lan::announce::Announced;
use crate::plugin::storefront::StoreConfig;

use super::types::{ConfigError, invalid};
use super::validate::{http_authority, secret_value};

pub(super) fn proxy_address(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
) -> Result<Option<ProxyAddress>, ConfigError> {
    get(name)
        .map(|text| {
            // 启动配置不在任何请求里，按默认语言报错（ADR-0043 的回退）。
            ProxyAddress::parse(&text, &crate::plugin::languages::Languages::default())
        })
        .transpose()
        .map_err(|e| invalid(name, &e))
}

/// `WONTON_DOH_URL`：链接预览经代理解析域名用的 DoH 服务器（ADR-0065）。
pub(super) fn doh_url(get: &impl Fn(&str) -> Option<String>) -> Result<Option<Url>, ConfigError> {
    get("WONTON_DOH_URL")
        .map(|text| {
            crate::plugin::egress::settings::parse_doh(&text)
                .map_err(|e| invalid("WONTON_DOH_URL", &e))
        })
        .transpose()
}

/// 我们运营的中继要的 VAPID 身份（ADR-0003 的 M2）：私钥文件和 `sub` 要么都设，要么都不设。
pub(super) fn vapid_settings(
    get: &impl Fn(&str) -> Option<String>,
) -> Result<(Option<String>, Option<String>), ConfigError> {
    let key = secret_value(get, "WONTON_PUSH_VAPID_KEY", "WONTON_PUSH_VAPID_KEY_FILE")?;
    let subject = get("WONTON_PUSH_VAPID_SUBJECT");
    match (key, subject) {
        (Some(key), Some(subject)) => Ok((Some(key), Some(subject))),
        (None, None) => Ok((None, None)),
        (Some(_), None) => Err(invalid("WONTON_PUSH_VAPID_SUBJECT", "设了私钥就要一起设")),
        (None, Some(_)) => Err(invalid("WONTON_PUSH_VAPID_KEY", "设了 sub 就要一起设")),
    }
}

/// 局域网地址的两个覆盖变量（ADR-0019）：`WONTON_LAN_ADDRESSES` 和 `WONTON_ANNOUNCE_ADDRESSES`。
pub(super) struct LanOverrides {
    pub(super) fixed: Option<Vec<IpAddr>>,
    pub(super) announce: Option<Vec<Announced>>,
}

pub(super) fn lan_addresses(
    get: &impl Fn(&str) -> Option<String>,
) -> Result<LanOverrides, ConfigError> {
    let fixed = get(crate::plugin::lan::ADDRESSES_VAR)
        .map(|text| crate::plugin::lan::parse_addresses(&text))
        .transpose()
        .map_err(|e| invalid("WONTON_LAN_ADDRESSES", &e))?;
    let announce = get(crate::plugin::lan::ANNOUNCE_VAR)
        .map(|text| crate::plugin::lan::announce::parse(&text))
        .transpose()
        .map_err(|e| invalid("WONTON_ANNOUNCE_ADDRESSES", &e))?;
    Ok(LanOverrides { fixed, announce })
}

pub(super) fn secs(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: u64,
) -> Result<Duration, ConfigError> {
    Ok(Duration::from_secs(parse(get, name, default)?))
}

/// 网关管 Bot 发消息的数字（ADR-0045）。0 没有意义：要么限要么不限，要不限就把数字放大，不设开关。
pub(super) fn send_limits(
    get: &impl Fn(&str) -> Option<String>,
) -> Result<SendLimits, ConfigError> {
    let limits = SendLimits {
        per_minute: parse(get, "WONTON_BOT_MSG_PER_MINUTE", 20)?,
        burst: parse(get, "WONTON_BOT_MSG_BURST", 10)?,
        hop_limit: parse(get, "WONTON_BOT_MSG_HOP_LIMIT", 20)?,
        idle_reset: secs(get, "WONTON_BOT_MSG_IDLE_RESET_SECS", 60 * 60)?,
    };
    for (name, value) in [
        ("WONTON_BOT_MSG_PER_MINUTE", limits.per_minute),
        ("WONTON_BOT_MSG_BURST", limits.burst),
        ("WONTON_BOT_MSG_HOP_LIMIT", limits.hop_limit),
    ] {
        (value > 0)
            .then_some(())
            .ok_or_else(|| invalid(name, "必须是正整数"))?;
    }
    Ok(limits)
}

/// 本机每个人发邀请、发消息的上限（ADR-0051）。0 没有意义：要不限就把数字放大。
pub(super) fn people_limits(
    get: &impl Fn(&str) -> Option<String>,
) -> Result<PeopleLimits, ConfigError> {
    let limits = PeopleLimits {
        invites_per_minute: parse(get, "WONTON_PEOPLE_INVITES_PER_MINUTE", 20)?,
        messages_per_minute: parse(get, "WONTON_PEOPLE_MESSAGES_PER_MINUTE", 60)?,
    };
    for (name, value) in [
        (
            "WONTON_PEOPLE_INVITES_PER_MINUTE",
            limits.invites_per_minute,
        ),
        (
            "WONTON_PEOPLE_MESSAGES_PER_MINUTE",
            limits.messages_per_minute,
        ),
    ] {
        (value > 0)
            .then_some(())
            .ok_or_else(|| invalid(name, "必须是正整数"))?;
    }
    Ok(limits)
}

/// 商店的设置：本地的官方索引目录（`WONTON_STORE_INDEX`），社区插件开不开（`WONTON_STORE_COMMUNITY`，on 或 off）。
pub(super) fn store_config(
    get: &impl Fn(&str) -> Option<String>,
) -> Result<StoreConfig, ConfigError> {
    let community = match get("WONTON_STORE_COMMUNITY").as_deref() {
        None | Some("on") => true,
        Some("off") => false,
        Some(other) => {
            return Err(invalid(
                "WONTON_STORE_COMMUNITY",
                &format!("只能是 on 或 off，不是 {other}"),
            ));
        }
    };
    Ok(StoreConfig {
        index_dir: get("WONTON_STORE_INDEX").map(PathBuf::from),
        community,
    })
}

pub(super) fn optional_authority(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
) -> Result<Option<String>, ConfigError> {
    get(name)
        .map(|url| http_authority(&url))
        .transpose()
        .map_err(|error| invalid(name, &error))
}

pub(super) fn parse<T: std::str::FromStr>(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: T,
) -> Result<T, ConfigError>
where
    T::Err: std::fmt::Display,
{
    match get(name) {
        None => Ok(default),
        Some(text) => text.parse().map_err(|e: T::Err| ConfigError::Invalid {
            name,
            message: e.to_string(),
        }),
    }
}
