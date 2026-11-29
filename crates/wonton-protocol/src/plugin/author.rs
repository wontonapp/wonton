use serde::{Deserialize, Serialize};

/// 插件包的作者，不一定是插件里那个应用的作者。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PluginAuthor {
    pub name: String,
    pub url: Option<String>,
}

/// 写这个插件的 Agent（ADR-0033）。Agent 的名字核实不了代码位置，所以不算 `provider`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PluginWriter {
    /// Agent 插件的 ID。
    pub plugin_id: String,
    /// Agent 的名字，如 `Hermes`，显示成“你的 Agent · Hermes”。
    pub title: String,
}
