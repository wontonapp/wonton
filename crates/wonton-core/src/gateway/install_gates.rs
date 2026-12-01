//! 装卸接口的角色门槛（ADR-0088）：`Allow` 放行，`AskAdmin` 发一张卡片给所有管理员并等回答，
//! `Deny` 与不认识的取值按最严处理。等卡片和执行都在后台任务里：设备的连接断了，管理员批准后
//! 照样执行（ADR-0016 的做法）；拒绝回 403 `permission_required{InstallApps}`，过期回 408
//! `confirmation_expired`。
//!
//! 详情和商店的 `installable`/`install_gate`、开放范围（`audience`）也在这里按人投影。
//!
//! 结果怎么收在 `outcome`，读请求体前的检查在 `checks`，发卡在 `cards`，安装、升级、卸载的门槛各在
//! `install`、`upgrade`、`uninstall`，按人投影在 `project`；这里只留 re-export。

mod cards;
mod checks;
mod install;
mod outcome;
mod project;
mod uninstall;
mod upgrade;

pub(crate) use checks::deny_check;
pub(crate) use install::{install_source, install_upload};
#[allow(unused_imports)] // 调用方靠类型推断收结果，不写路径；保留原来的导出面
pub(crate) use outcome::{GateOutcome, Outcome, settle};
pub(crate) use project::{project_detail, project_preview, project_store};
pub(crate) use uninstall::uninstall;
pub(crate) use upgrade::upgrade;
