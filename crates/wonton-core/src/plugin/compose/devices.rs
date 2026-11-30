//! Compose 的固定设备映射。

use serde::Deserialize;

use super::super::languages::Languages;
use crate::l10n::text;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum DeviceEntry {
    Short(String),
    Long(LongDevice),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LongDevice {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub path_on_host: Option<String>,
    #[serde(default)]
    pub path_in_container: Option<String>,
    #[serde(default)]
    pub permissions: Option<String>,
    #[serde(default)]
    pub cgroup_permissions: Option<String>,
}

impl DeviceEntry {
    pub fn paths(&self, langs: &Languages) -> Result<(String, String, String), String> {
        match self {
            Self::Short(text) => {
                let parts: Vec<&str> = text.split(':').collect();
                let (source, target, permissions) = match parts.as_slice() {
                    [source, target] => (*source, *target, "rwm"),
                    [source, target, permissions] => (*source, *target, *permissions),
                    _ => return Err(device_format(text, langs)),
                };
                Ok((source.to_owned(), target.to_owned(), permissions.to_owned()))
            }
            Self::Long(device) => {
                let source = device
                    .source
                    .clone()
                    .or_else(|| device.path_on_host.clone())
                    .ok_or_else(|| {
                        text(langs, "plugin-install-compose-device-missing-source", &[])
                    })?;
                let target = device
                    .target
                    .clone()
                    .or_else(|| device.path_in_container.clone())
                    .ok_or_else(|| {
                        text(langs, "plugin-install-compose-device-missing-target", &[])
                    })?;
                let permissions = device
                    .permissions
                    .clone()
                    .or_else(|| device.cgroup_permissions.clone())
                    .unwrap_or_else(|| "rwm".to_owned());
                Ok((source, target, permissions))
            }
        }
    }
}

fn device_format(raw: &str, langs: &Languages) -> String {
    text(
        langs,
        "plugin-install-compose-device-format",
        &[("text", raw.into())],
    )
}
