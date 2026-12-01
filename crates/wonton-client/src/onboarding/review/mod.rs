//! 最后一页（ADR-0038）：列出选择和插件权限；点完成后保存资料和“走完了”，再在后台装应用。
//! 模型页里的操作当场存进 Bot，不属于引导提交；点完成之前这里只取安装预览。
//!
//! 各职责分在同名子模块。

mod commit;
mod enter;
mod entries;
mod entry;
mod installs;
mod problems;
mod states;

pub(super) use entry::ReviewEntry;
pub(super) use states::{can_commit, follow_tasks};
