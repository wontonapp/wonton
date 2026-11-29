//! `wonton__pin_page`、`wonton__unpin_page`、`wonton__list_pinned_pages`（ADR-0052 的“Bot 往面板上放页面”）。
//!
//! Bot 只能钉到它自己的房间或主面板；页面是已装插件里的一页、公网网页或插件的 MCP Apps 界面。
//! 页面存在服务器核心的钉页记录里，也算进面板 5 页的上限。第一次往主面板钉要在 Bot 的房间里问主人一次，
//! 同意后这个 Bot 以后不再问；钉进自己的房间不问。Bot 钉的页面在 App 里和用户放的合在一起。

mod args;
mod call;
mod confirm;
mod context;
mod definitions;
mod errors;
mod execute;

pub(super) use call::call;
pub(super) use definitions::{LIST, PIN, UNPIN, definitions};
