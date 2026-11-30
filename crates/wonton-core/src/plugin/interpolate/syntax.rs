//! 在出错的 `$` 处造格式错误：整条长字符串不进错误，只留前后一点片段。

use super::{InterpolateError, SNIPPET_CONTEXT, SyntaxError};

/// 在字节偏移 `at` 处的 `$` 报格式错误：偏移换成字符数，片段只取前后各约 [`SNIPPET_CONTEXT`]
/// 个字符，整条长字符串不进错误。
pub(super) fn syntax_error(input: &str, at: usize, shell_dollar: bool) -> InterpolateError {
    let offset = input[..at].chars().count();
    InterpolateError::Syntax {
        err: SyntaxError {
            offset,
            snippet: snippet(input, offset),
            shell_dollar,
        },
        path: String::new(),
    }
}

/// 出错处前后各约 [`SNIPPET_CONTEXT`] 个字符的片段：换行显示成 `\n`，截掉的部分用 `…` 标出。
fn snippet(input: &str, at: usize) -> String {
    let start = at.saturating_sub(SNIPPET_CONTEXT);
    let end = at + SNIPPET_CONTEXT;
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    for (i, c) in input.chars().enumerate().skip(start) {
        if i > end {
            break;
        }
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    if end + 1 < input.chars().count() {
        out.push('…');
    }
    out
}
