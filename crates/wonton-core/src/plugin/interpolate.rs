//! Compose 变量插值：`$VAR`、`${VAR}`、`${VAR:-默认}`、`${VAR-默认}`、`${VAR:?错误}`、
//! `${VAR?错误}`、`${VAR:+替换}`、`${VAR+替换}`，`$$` 表示字面量 `$`。
//!
//! 与 docker compose 不同，未定义且没有默认值的变量直接报错，而不是替换成空串：
//! 插件引用了核心不提供的变量，说明清单和权限不匹配，必须在安装前暴露出来。
//!
//! 扫描引用在 `expansion`，求值在 `eval` 和 `required`，递归 JSON 在 `walk`，
//! 错误定位在 `error` 和 `syntax`。

mod error;
mod eval;
mod expansion;
mod required;
mod syntax;
mod vars;
mod walk;

#[cfg(test)]
mod tests;

/// 片段在出错处前后各取多少个字符。
const SNIPPET_CONTEXT: usize = 20;

/// 错误带字段路径：递归走 JSON 值时由映射的键和序列的下标拼出来（如 `entrypoint[2]`）；
/// 直接对一条字符串插值（配置的 content）时路径为空。
#[derive(Debug, PartialEq, Eq)]
pub enum InterpolateError {
    Missing {
        name: String,
        path: String,
    },
    Required {
        name: String,
        message: String,
        path: String,
    },
    Syntax {
        err: SyntaxError,
        path: String,
    },
}

/// 插值格式错误的位置：错在这条字符串里第几个字符、前后长什么样、是不是忘了 `$$` 转义。
#[derive(Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// 出错位置在这条字符串里的偏移，从 0 数（第一个字符是 0）；给人看的“第 N 个字符”是它加 1。
    pub offset: usize,
    /// 出错处前后各约 [`SNIPPET_CONTEXT`] 个字符，换行显示成 `\n`，截掉的部分用 `…` 标出。
    pub snippet: String,
    /// `$` 后面跟了 shell 才有的写法（`$@`、`$(…)`、`$1`…），提示用 `$$` 转义。
    pub shell_dollar: bool,
}

pub use eval::interpolate;
pub use required::references;
pub use vars::{UsedVars, Vars};
pub use walk::interpolate_value;
