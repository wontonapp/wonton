//! 设置值（ADR-0077）：App 的类型和 JSON 互转、默认值、逐项校验和大小上限。
//!
//! 值的类型和上限在 `types`，默认值在 `defaults`，逐项校验在 `validate`，安装和写请求的值在 `build`，
//! 表单问题在 `problems`，注入变量在 `vars`，表单形状在 `form`；这里只留 re-export。

mod build;
mod defaults;
mod form;
mod problems;
mod types;
mod validate;
mod vars;

pub(crate) use build::{initial, merged};
pub(crate) use defaults::defaults;
pub(crate) use form::form;
pub(crate) use problems::problems;
pub(crate) use types::Values;
#[cfg(test)]
pub(crate) use types::{MAX_ITEMS, MAX_STRING_BYTES};
#[cfg(test)]
pub(crate) use validate::validate;
pub(crate) use vars::vars;
