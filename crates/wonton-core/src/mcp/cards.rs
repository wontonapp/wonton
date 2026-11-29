//! 确认卡片的内容（ADR-0016）：标题、说明行、按钮。文字都由核心写好，App 原样渲染。

mod actions;
mod draft;
mod install;
mod permission;
mod render;
mod text;
mod tool;

pub use actions::{agent_permission, pin_main, save_file, uninstall};
pub use draft::Draft;
pub use install::{agent_install, agent_update, install};
pub(crate) use permission::set_permission;
pub(super) use render::permission_lines;
pub use render::{added_lines, highest_confirm, risky_lines};
pub(crate) use render::{highest_confirm_for, mark_nvme_risk};
pub(crate) use text::line;
pub use text::text;
pub use tool::tool_call;

pub use crate::plugin::views::permission_text as permission;
