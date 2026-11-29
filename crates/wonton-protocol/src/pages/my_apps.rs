use serde::{Deserialize, Serialize};

use super::TabRef;

/// 我的应用里的一行是谁。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MyAppRef {
    /// 一个插件：Bot 插件开和它的私聊，其余开它的第一个页面。
    Plugin { plugin_id: String },
    /// 插件里的某一页或公网网页，单独加进来的一行。
    Page { tab: TabRef },
}

/// 我的应用里的一条，存账号数据。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct MyAppEntry {
    pub app: MyAppRef,
    /// 用户给这一行改的名字（公网网页行常用），没改时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}
