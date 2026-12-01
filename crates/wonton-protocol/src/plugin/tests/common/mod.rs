//! 共享夹具：各接口文档的完整样例、权限行、图标和 JSON 往返。

use serde::{Deserialize, Serialize};

use super::*;

mod detail;
mod install;
mod installed;
mod store;

pub(crate) use detail::detail;
pub(crate) use install::preview;
pub(crate) use installed::installed;
pub(crate) use store::store;

pub(crate) fn icon(hash: &str) -> PluginIcon {
    PluginIcon {
        small: PluginImage {
            path: format!("/_wonton/api/images/{hash}/icon-192.png"),
        },
        large: PluginImage {
            path: format!("/_wonton/api/images/{hash}/icon-512.png"),
        },
    }
}

pub(crate) fn permission(
    permission: &str,
    text: &str,
    risk: Option<PermissionRisk>,
) -> PermissionLine {
    PermissionLine {
        permission: permission.into(),
        text: text.into(),
        risk,
        notice: None,
        supported: true,
        added: false,
        optional: false,
        enabled: false,
        off_loss: None,
        opened: None,
    }
}

pub(crate) fn round_trip<T>(value: &T) -> T
where
    T: Serialize + for<'de> Deserialize<'de>,
{
    serde_json::from_str(&serde_json::to_string(value).unwrap()).unwrap()
}
