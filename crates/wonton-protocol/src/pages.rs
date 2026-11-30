//! 页面（ADR-0095）：引用、状态，和打开页面用的栈。
//!
//! 应用页只有一种打开方式：压进栈、整页铺满（壳按 [`TabPage`] 渲染），关闭弹栈。
//! 我的应用、面板、深链都用 [`TabRef`] 指页面，壳不自己拼。

mod candidates;
mod media_prompt;
mod my_apps;
mod page;
mod problem;
mod stack;
mod tab;
mod tab_ref;
mod view_model;

pub use candidates::{CandidatePlugin, TabCandidate};
pub use media_prompt::TabMediaPrompt;
pub use my_apps::{MyAppEntry, MyAppRef};
pub use page::{NativePage, TabIcon, TabLoadFailure, TabPage, TabState};
pub use problem::{PagesFailure, PagesProblem};
pub use stack::{KEEP_ALIVE_PAGES, OpenPage};
pub use tab::{PluginTab, TabLayout};
pub use tab_ref::TabRef;
pub use view_model::PagesViewModel;

#[cfg(test)]
mod tests;
