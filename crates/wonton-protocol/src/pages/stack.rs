use serde::{Deserialize, Serialize};

use super::{TabPage, TabRef};

/// 栈里最多保活几个页面的网页（栈顶往下数）。每多一个多一份整个第三方网页的内存，
/// 和面板的 [`crate::MAX_PANEL_PAGES`] 同一个考虑。
pub const KEEP_ALIVE_PAGES: usize = 3;

/// 栈里的一页，壳按它显示胶囊和页面容器。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct OpenPage {
    pub tab: TabRef,
    pub page: TabPage,
}
