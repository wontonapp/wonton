//! 收件箱条目的字段校验（ADR-0119）：核心建条目和作答时都先过这里，超限报 `invalid_input`，不截断。
//!
//! 只校验形状和上限，不判断权限、期限和上限条数（那些在核心的收件箱实现里）。错误带字段名，壳能指到哪一项。

/// 动作。
mod action;
/// 客户端提交的答案和它与条目的对应。
mod answer;
/// 问题卡、题目和选项。
mod choice;
/// 确认卡。
mod confirm;
/// 字段错误和上限辅助。
mod error;
/// 动作、选项和条目 id。
mod id;
/// 整条条目的形状。
mod item;
/// 资源地址、网络名单和链接。
mod network;
/// 选项按题干顺序重排。
mod view;

pub use answer::{validate_answer, validate_answer_input};
pub use choice::validate_choice;
pub use error::InboxInvalid;
pub use id::validate_action_id;
pub use item::{answerable, validate_item};
pub use network::{normalize_network_domain, validate_link, validate_network_domains};
pub use view::ordered_selection;
