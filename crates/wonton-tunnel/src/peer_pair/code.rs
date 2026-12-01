//! 出码方的配对码：`wonton://peer?…` 的解析和写出。

use std::fmt;
use std::str::FromStr;

use iroh::{EndpointAddr, EndpointId, RelayUrl};
use url::Url;

use super::{CODE_VERSION, PeerPairToken};

/// 出码方的配对码，一直有效到主人重置。
#[derive(Clone, PartialEq, Eq)]
pub struct PeerPairingCode {
    /// 出码方的 endpoint ID，也是之后联邦和对端认定的身份。服务器名和它的绑定只在配对时定下（ADR-0050）。
    pub server_id: EndpointId,
    /// 出码方的中继地址。码里不带直连地址，对方经中继连上后由 iroh 自己找直连的路。
    pub relay_urls: Vec<RelayUrl>,
    /// 出码方的 Matrix 服务器名，永久不变（ADR-0009 的“补充：Matrix 的服务器名”）。
    pub server_name: String,
    /// 出码方的请求令牌：只说明对方拿到过这张码，把关的是主人点同意。
    pub token: PeerPairToken,
}

impl fmt::Debug for PeerPairingCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PeerPairingCode")
            .field("server_id", &self.server_id.fmt_short().to_string())
            .field("relay_urls", &self.relay_urls)
            .field("server_name", &self.server_name)
            .field("token", &self.token)
            .finish()
    }
}

/// 扫到的不是能用的服务器配对码。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidPeerCode {
    #[error("不是云吞的服务器配对码")]
    NotPeerCode,
    /// 配对码比这个核心新：要更新核心，换一个码没有用。
    #[error("配对码的格式版本是 {0}，这个核心认不出，请更新核心")]
    UnsupportedVersion(String),
    #[error("配对码里的{field}不对：{reason}")]
    Malformed { field: &'static str, reason: String },
}

impl PeerPairingCode {
    /// 解析二维码里的文字。
    pub fn parse(text: &str) -> Result<Self, InvalidPeerCode> {
        let url = Url::parse(text.trim()).map_err(|_| InvalidPeerCode::NotPeerCode)?;
        if url.scheme() != "wonton" || url.host_str() != Some("peer") {
            return Err(InvalidPeerCode::NotPeerCode);
        }
        let mut fields = Fields::default();
        for (key, value) in url.query_pairs() {
            fields.push(&key, value.into_owned());
        }
        match fields.version.as_deref() {
            Some(CODE_VERSION) => {}
            Some(other) => return Err(InvalidPeerCode::UnsupportedVersion(other.to_owned())),
            None => return Err(malformed("版本", "缺少 v")),
        }
        fields.build()
    }

    /// 写成二维码里的文字。
    pub fn to_uri(&self) -> String {
        let mut url = Url::parse("wonton://peer").expect("固定的地址总能解析");
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("v", CODE_VERSION);
            query.append_pair("id", &self.server_id.to_string());
            for relay in &self.relay_urls {
                query.append_pair("relay", relay.as_str());
            }
            query.append_pair("name", &self.server_name);
            query.append_pair("token", self.token.expose());
        }
        url.into()
    }

    /// 连出码方用的地址：只有中继，直连地址由 iroh 自己找。
    pub fn server_addr(&self) -> EndpointAddr {
        let mut addr = EndpointAddr::new(self.server_id);
        for relay in &self.relay_urls {
            addr = addr.with_relay_url(relay.clone());
        }
        addr
    }
}

#[derive(Default)]
struct Fields {
    version: Option<String>,
    id: Option<String>,
    relays: Vec<String>,
    name: Option<String>,
    token: Option<String>,
}

impl Fields {
    /// 不认识的参数忽略，同一个版本里可以往码里加可选的字段。
    fn push(&mut self, key: &str, value: String) {
        match key {
            "v" => self.version = Some(value),
            "id" => self.id = Some(value),
            "relay" => self.relays.push(value),
            "name" => self.name = Some(value),
            "token" => self.token = Some(value),
            _ => {}
        }
    }

    fn build(self) -> Result<PeerPairingCode, InvalidPeerCode> {
        let server_id = self
            .id
            .as_deref()
            .ok_or_else(|| malformed("出码方 ID", "缺少 id"))
            .and_then(|id| {
                EndpointId::from_str(id).map_err(|e| malformed("出码方 ID", &e.to_string()))
            })?;
        let relay_urls = self
            .relays
            .iter()
            .map(|relay| {
                RelayUrl::from_str(relay)
                    .map(crate::relays::canonical_url)
                    .map_err(|e| malformed("中继地址", &e.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if relay_urls.is_empty() {
            return Err(malformed("出码方地址", "没有中继地址"));
        }
        let server_name = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty() && name.len() <= 253)
            .ok_or_else(|| malformed("服务器名", "缺少 name 或为空"))?
            .to_owned();
        let token = self
            .token
            .as_deref()
            .and_then(PeerPairToken::from_hex)
            .ok_or_else(|| malformed("令牌", "应为 32 位十六进制小写"))?;
        Ok(PeerPairingCode {
            server_id,
            relay_urls,
            server_name,
            token,
        })
    }
}

fn malformed(field: &'static str, reason: &str) -> InvalidPeerCode {
    InvalidPeerCode::Malformed {
        field,
        reason: reason.to_owned(),
    }
}
