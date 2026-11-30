//! `network_mode` 的取值。

use serde::Deserialize;

/// `service:` 只能借用同插件中不另设网络模式的服务。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum NetworkMode {
    None,
    Host,
    Service(String),
}

impl TryFrom<String> for NetworkMode {
    type Error = &'static str;

    fn try_from(mut value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "none" => Ok(Self::None),
            "host" => Ok(Self::Host),
            _ if value.starts_with("service:") && value.len() > "service:".len() => {
                value.drain(.."service:".len());
                Ok(Self::Service(value))
            }
            _ => Err("network_mode 只接受 none、host 或 service:<本插件的服务名>"),
        }
    }
}
