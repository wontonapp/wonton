//! 解析 `$` 后面的一个引用：`$$` 转义、`${...}` 的括号与操作符、变量名。

use super::InterpolateError;
use super::syntax::syntax_error;

pub(super) enum Expansion<'a> {
    Escaped,
    Plain(&'a str),
    Braced { name: &'a str, op: &'a str },
}

/// `at` 指向 `$`；扫描引用和实际求值共用转义、变量名和括号的解析。
pub(super) fn expansion(input: &str, at: usize) -> Result<(Expansion<'_>, &str), InterpolateError> {
    let after = &input[at + 1..];
    if let Some(tail) = after.strip_prefix('$') {
        return Ok((Expansion::Escaped, tail));
    }
    if let Some(body) = after.strip_prefix('{') {
        let end = matching_brace(body).ok_or_else(|| syntax_error(input, at, false))?;
        let inner = &body[..end];
        let len = name_len(inner);
        if len == 0 {
            return Err(syntax_error(input, at, false));
        }
        let (name, op) = inner.split_at(len);
        if !op.is_empty()
            && ![":-", "-", ":?", "?", ":+", "+"]
                .iter()
                .any(|prefix| op.starts_with(prefix))
        {
            return Err(syntax_error(input, at, false));
        }
        return Ok((Expansion::Braced { name, op }, &body[end + 1..]));
    }
    let len = name_len(after);
    if len == 0 {
        return Err(syntax_error(input, at, shell_special(after)));
    }
    Ok((Expansion::Plain(&after[..len]), &after[len..]))
}

/// 返回与开头 `${` 配对的 `}` 在 `body` 中的位置，支持嵌套的 `${...}`。
fn matching_brace(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'$' if bytes.get(i + 1) == Some(&b'$') => i += 1,
            b'$' if bytes.get(i + 1) == Some(&b'{') => {
                depth += 1;
                i += 1;
            }
            b'}' if depth == 0 => return Some(i),
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

fn name_len(text: &str) -> usize {
    text.bytes()
        .enumerate()
        .take_while(|(i, b)| {
            b.is_ascii_alphabetic() || *b == b'_' || (*i > 0 && b.is_ascii_digit())
        })
        .count()
}

/// `$` 后面跟的是 shell 才有的写法（`$(…)`、`$@`、`$*`、`$#`、`$?`、`$!`、`$1`、`$-`）：
/// compose 没有这些，多半是想原样写 `$` 而忘了 `$$`。
fn shell_special(after: &str) -> bool {
    matches!(
        after.chars().next(),
        Some('(' | '@' | '*' | '#' | '?' | '!' | '-' | '0'..='9')
    )
}
