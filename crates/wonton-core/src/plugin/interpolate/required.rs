//! 只收集没有默认值的引用；分支里的必需变量也算，转义和错误消息里的文字不算。

use super::InterpolateError;
use super::expansion::{Expansion, expansion};

pub fn references(input: &str, found: &mut impl FnMut(&str)) -> Result<(), InterpolateError> {
    let mut rest = input;
    while let Some(pos) = rest.find('$') {
        let at = input.len() - rest.len() + pos;
        let (token, tail) = expansion(input, at)?;
        match token {
            Expansion::Escaped => {}
            Expansion::Plain(name) => found(name),
            Expansion::Braced { name, op } => {
                if op.is_empty() || op.starts_with(":?") || op.starts_with('?') {
                    found(name);
                }
                // 必填项的错误信息不做插值，与实际求值一致。
                if let Some(word) = [":-", "-", ":+", "+"]
                    .iter()
                    .find_map(|prefix| op.strip_prefix(prefix))
                {
                    references(word, found)?;
                }
            }
        }
        rest = tail;
    }
    Ok(())
}
