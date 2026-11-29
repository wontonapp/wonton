//! 健康检查：等待容器达到 compose 依赖条件，安装完成前确认每个容器健康、网页可访问。

mod background;
mod classify;
mod probe;
mod report;
mod scheduler;

pub use background::{check_now, wait_webui};
pub use classify::{Checked, HealthError, Readiness, Target};
pub use probe::WebuiHealth;
pub(super) use scheduler::{wait_for, wait_for_all};
