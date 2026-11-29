use serde::{Deserialize, Serialize};

use super::TabRef;
use crate::PluginIcon;

/// 一个可以加进我的应用、或者放进面板的页面。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TabCandidate {
    pub tab: TabRef,
    /// 插件页才有。
    pub plugin: Option<CandidatePlugin>,
}

/// 候选里的插件页，按插件显示：列表里每一项都用插件自己的图标，和"全部应用"一样。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CandidatePlugin {
    pub title: String,
    /// 页面的名字；插件声明了不止一个页面时才有。
    pub page_title: Option<String>,
    /// 没有时壳画占位。
    pub icon: Option<PluginIcon>,
}
