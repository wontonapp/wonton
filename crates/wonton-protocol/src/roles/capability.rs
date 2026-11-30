//! 给插件看的能力和 AI 级别。

use serde::{Deserialize, Serialize};

/// 总线转给插件的 `tools/call` 在 `_meta` 里带这一项：替谁办事的那个人在这个插件里的能力（[`Capability`] 的列表）。
/// 和 [`crate::TOOL_CALL_USER_META`] 一起带，不带人时也不带它。
pub const TOOL_CALL_CAPABILITIES_META: &str = "app.wonton/capabilities";

/// 网关代登录转给插件网页的请求头：[`Capability`] 的列表，逗号分隔。页面自己带的同名头丢掉。
pub const CAPABILITIES_HEADER: &str = "x-wonton-capabilities";

/// Bot 容器里的环境变量：归属人的 [`super::AiLevel`]；共享 Bot 取用它的人里最低的。Bot 插件凭它锁模式。
pub const BOT_AI_LEVEL_ENV: &str = "WONTON_BOT_AI_LEVEL";

/// OIDC 的 `groups` 里每个人都有的组。
pub const OIDC_USER_GROUP: &str = "user";

/// 给插件看的能力。角色名只在 App 里显示，插件按能力判断。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// 是这个应用的管理员（[`super::Permissions::plugin_admin`]）。OIDC 的 `groups` 里也是这个名字。
    PluginAdmin,
    #[serde(other)]
    Other,
}

impl Capability {
    /// 写进 `groups`、请求头和 `_meta` 的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PluginAdmin => "plugin_admin",
            Self::Other => "other",
        }
    }
}
