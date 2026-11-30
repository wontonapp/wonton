//! 二维码里的配对码：[`PairingCode`] 和 `wonton://pair?…` 文字两头互转，扫到的坏码按 [`InvalidCode`] 说明。
//!
//! 不认识的参数忽略，同一个版本里可以往码里加可选的字段；格式不兼容地变化时给 [`CODE_VERSION`] 加一。

use std::fmt;
use std::net::SocketAddr;
use std::str::FromStr;

use iroh::{EndpointAddr, EndpointId};
use url::Url;

use crate::relays::RelayView;

use super::PairingSecret;

/// 二维码里的配对码版本。格式不兼容地变化时加一，旧 App 认出来后提示更新，而不是当成坏码。
const CODE_VERSION: &str = "0";

/// 二维码里的一次性配对码。
#[derive(Clone, PartialEq, Eq)]
pub struct PairingCode {
    pub server_id: EndpointId,
    /// 服务端的中继表：地址、可选准入令牌、档位（ADR-0048）。
    pub relays: Vec<RelayView>,
    /// 手机能直接到达的地址，例如局域网 IP 加核心发布的隧道端口。至少要有一个中继地址或直连地址：
    /// n0 的地址发现在国内靠不住（ADR-0004）。
    pub direct_addrs: Vec<SocketAddr>,
    /// 本地代理只转发这个域名和它的子域名（ADR-0004）。小写，不带末尾的点。
    pub base_domain: String,
    /// 核心自己的地址（经隧道访问），协议和端口由核心的公开入口决定。主机名就是基础域名。
    pub core_url: Url,
    pub secret: PairingSecret,
}

impl fmt::Debug for PairingCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairingCode")
            .field("server_id", &self.server_id.fmt_short().to_string())
            .field("relays", &self.relays)
            .field("direct_addrs", &self.direct_addrs)
            .field("base_domain", &self.base_domain)
            .field("core_url", &self.core_url.as_str())
            .field("secret", &self.secret)
            .finish()
    }
}

/// 扫到的不是能用的配对码。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidCode {
    #[error("not a Wonton pairing code")]
    NotPairingCode,
    /// 配对码比这个 App 新：要更新 App，换一个码没有用。
    #[error("pairing code format version {0} is not recognized by this app; update the app")]
    UnsupportedVersion(String),
    #[error("invalid {field} in the pairing code: {reason}")]
    Malformed { field: &'static str, reason: String },
}

impl PairingCode {
    /// 解析二维码里的文字。
    pub fn parse(text: &str) -> Result<Self, InvalidCode> {
        let url = Url::parse(text.trim()).map_err(|_| InvalidCode::NotPairingCode)?;
        if url.scheme() != "wonton" || url.host_str() != Some("pair") {
            return Err(InvalidCode::NotPairingCode);
        }
        let mut fields = Fields::default();
        for (key, value) in url.query_pairs() {
            fields.push(&key, value.into_owned());
        }
        match fields.version.as_deref() {
            Some(CODE_VERSION) => {}
            Some(other) => return Err(InvalidCode::UnsupportedVersion(other.to_owned())),
            None => return Err(malformed("version", "missing v")),
        }
        fields.build()
    }

    /// 写成二维码里的文字。
    pub fn to_uri(&self) -> String {
        let mut url = Url::parse("wonton://pair").expect("the fixed URL always parses");
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("v", CODE_VERSION);
            query.append_pair("id", &self.server_id.to_string());
            // 整张中继表（连令牌和档位）放在一个参数里，和 `/_wonton/api/tunnel` 的 `relays` 同一个写法。
            let relays = serde_json::to_string(&self.relays)
                .expect("the relay table always serializes to JSON");
            query.append_pair("relays", &relays);
            for addr in &self.direct_addrs {
                query.append_pair("addr", &addr.to_string());
            }
            query.append_pair("domain", &self.base_domain);
            query.append_pair("core", self.core_url.as_str());
            query.append_pair("secret", self.secret.expose());
        }
        url.into()
    }

    /// 连服务端用的地址。
    pub fn server_addr(&self) -> EndpointAddr {
        let mut addr = EndpointAddr::new(self.server_id);
        for relay in &self.relays {
            addr = addr.with_relay_url(relay.url.clone());
        }
        for ip in &self.direct_addrs {
            addr = addr.with_ip_addr(*ip);
        }
        addr
    }
}

#[derive(Default)]
struct Fields {
    version: Option<String>,
    id: Option<String>,
    relays: Option<String>,
    addrs: Vec<String>,
    domain: Option<String>,
    core: Option<String>,
    secret: Option<String>,
}

impl Fields {
    /// 不认识的参数忽略，同一个版本里可以往码里加可选的字段。
    fn push(&mut self, key: &str, value: String) {
        match key {
            "v" => self.version = Some(value),
            "id" => self.id = Some(value),
            "relays" => self.relays = Some(value),
            "addr" => self.addrs.push(value),
            "domain" => self.domain = Some(value),
            "core" => self.core = Some(value),
            "secret" => self.secret = Some(value),
            _ => {}
        }
    }

    fn build(self) -> Result<PairingCode, InvalidCode> {
        let server_id = self
            .id
            .as_deref()
            .ok_or_else(|| malformed("server ID", "missing id"))
            .and_then(|id| {
                EndpointId::from_str(id).map_err(|e| malformed("server ID", &e.to_string()))
            })?;
        let relays = match self.relays.as_deref() {
            Some(text) => serde_json::from_str::<Vec<RelayView>>(text)
                .map_err(|e| malformed("relay table", &e.to_string()))?,
            None => Vec::new(),
        }
        .into_iter()
        .map(crate::relays::canonical_view)
        .collect::<Vec<_>>();
        for relay in &relays {
            relay
                .validate()
                .map_err(|reason| malformed("relay table", &reason))?;
        }
        let direct_addrs = self
            .addrs
            .iter()
            .map(|addr| {
                SocketAddr::from_str(addr).map_err(|e| malformed("direct address", &e.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if relays.is_empty() && direct_addrs.is_empty() {
            return Err(malformed(
                "server address",
                "no relay URL or direct address",
            ));
        }
        let base_domain = base_domain(self.domain.as_deref())?;
        let core_url = core_url(self.core.as_deref(), &base_domain)?;
        let secret = self
            .secret
            .as_deref()
            .and_then(PairingSecret::from_hex)
            .ok_or_else(|| malformed("pairing secret", "expected 32 lowercase hex digits"))?;
        Ok(PairingCode {
            server_id,
            relays,
            direct_addrs,
            base_domain,
            core_url,
            secret,
        })
    }
}

fn base_domain(text: Option<&str>) -> Result<String, InvalidCode> {
    let text = text.ok_or_else(|| malformed("base domain", "missing domain"))?;
    let domain = text.trim_end_matches('.').to_ascii_lowercase();
    let valid_label = |label: &str| {
        !label.is_empty()
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if domain.split('.').all(valid_label) {
        Ok(domain)
    } else {
        Err(malformed("base domain", text))
    }
}

fn core_url(text: Option<&str>, domain: &str) -> Result<Url, InvalidCode> {
    let text = text.ok_or_else(|| malformed("core URL", "missing core"))?;
    let url = Url::parse(text).map_err(|e| malformed("core URL", &e.to_string()))?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if matches!(url.scheme(), "http" | "https") && host == domain {
        Ok(url)
    } else {
        Err(malformed(
            "core URL",
            &format!("must be an http(s) URL under {domain}"),
        ))
    }
}

fn malformed(field: &'static str, reason: &str) -> InvalidCode {
    InvalidCode::Malformed {
        field,
        reason: reason.to_owned(),
    }
}
