use iroh::RelayUrl;
use serde::{Deserialize, Serialize};
use wonton_tunnel::relays::{
    Relay, RelayTable, RelayToken, n0_relays, relay_from_item, relay_url_text,
};

/// 一张表最多这么多项。够用（n0 一组三台、我们自己的几台、主人自己的几台），也挡住粘贴进来的
/// 巨大列表每拍都扫一遍。
pub(super) const MAX_RELAYS: usize = 64;

/// 主人配置的一层：表本身，以及要不要 n0 兜底。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerLayer {
    pub(super) relays: RelayTable,
    pub(super) n0: bool,
}

impl OwnerLayer {
    /// 解析 `WONTON_RELAYS`：和 [`RelayTable::parse`] 同一种写法，多一个 `no-n0` 关键字（放在
    /// 哪一档都行，去掉内置的 n0 兜底）。
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        if text.trim().is_empty() {
            return Err("WONTON_RELAYS 是空的".to_owned());
        }
        let mut n0 = true;
        let mut relays: Vec<Relay> = Vec::new();
        let mut remove: Vec<RelayUrl> = Vec::new();
        for (index, tier_text) in text.split(';').enumerate() {
            let tier = u8::try_from(index).map_err(|_| "档位太多".to_owned())?;
            for item in tier_text.split(',') {
                let item = item.trim();
                match item {
                    "" => return Err(format!("第 {} 档里有空的中继项", index + 1)),
                    "no-n0" => {
                        n0 = false;
                        continue;
                    }
                    "n0" => relays.extend(n0_relays(tier)),
                    _ => {
                        if let Some(url) = item.strip_prefix('!') {
                            if url == "n0" {
                                remove.extend(n0_relays(0).map(|relay| relay.url));
                            } else {
                                remove.push(relay_from_item(url, tier)?.url);
                            }
                        } else {
                            relays.push(relay_from_item(item, tier)?);
                        }
                    }
                }
            }
        }
        Ok(Self {
            relays: RelayTable::from_relays(relays).with_remove(remove),
            n0,
        })
    }
}

/// `relays.json` 的内容。`version` 留给以后改格式，现在只认 1。
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct OwnerFile {
    #[serde(default)]
    pub(super) version: u32,
    /// 默认 true；文件里没写时保留 n0 兜底。
    #[serde(default = "yes")]
    pub(super) n0: bool,
    #[serde(default)]
    pub(super) relays: Vec<OwnerEntry>,
    #[serde(default)]
    pub(super) remove: Vec<String>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct OwnerEntry {
    url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quic_port: Option<u16>,
    #[serde(default)]
    tier: u8,
}

impl OwnerFile {
    pub(super) fn to_layer(&self) -> Result<OwnerLayer, String> {
        if self.version > 1 {
            return Err(format!("版本 {} 比这个核心新", self.version));
        }
        if self.relays.len() > MAX_RELAYS {
            return Err(format!("中继超过 {MAX_RELAYS} 条"));
        }
        let mut relays = Vec::with_capacity(self.relays.len());
        for entry in &self.relays {
            relays.push(parse_entry(
                &entry.url,
                entry.token.as_deref(),
                entry.quic_port,
                entry.tier,
            )?);
        }
        let remove = self
            .remove
            .iter()
            .map(|url| relay_from_item(url, 0).map(|relay| relay.url))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(OwnerLayer {
            relays: RelayTable::from_relays(relays).with_remove(remove),
            n0: self.n0,
        })
    }

    pub(super) fn from_layer(layer: &OwnerLayer, remove: Vec<RelayUrl>) -> Self {
        Self {
            version: 1,
            n0: layer.n0,
            relays: layer
                .relays
                .relays()
                .iter()
                .map(|relay| OwnerEntry {
                    url: relay_url_text(&relay.url),
                    token: relay.token.as_ref().map(|token| token.expose().to_owned()),
                    quic_port: relay.quic_port,
                    tier: relay.tier,
                })
                .collect(),
            remove: remove.into_iter().map(|url| relay_url_text(&url)).collect(),
        }
    }
}

pub(super) fn parse_entry(
    url: &str,
    token: Option<&str>,
    quic_port: Option<u16>,
    tier: u8,
) -> Result<Relay, String> {
    let mut relay = relay_from_item(url, tier)?;
    if let Some(token) = token {
        relay.token = Some(RelayToken::new(token));
    }
    relay.quic_port = quic_port.or(relay.quic_port);
    relay.validate()?;
    Ok(relay)
}
