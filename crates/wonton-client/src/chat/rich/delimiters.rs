#[allow(unused_imports)] // 文档链接指着这里。
use super::block::Builder;

const ZERO_WIDTH_SPACE: char = '\u{200B}';

/// CommonMark 判断定界符时假定词之间有空格：`这是**“重点”**吧`、`**注意：**内容` 里的 `**` 一边贴标点、一边贴中文，
/// 不算定界符，不但原样显示，还会和后面的 `**` 错配。pulldown-cmark 没有这方面的选项，所以在定界符靠标点的一侧插一个
/// 零宽空格，它既不算空白也不算标点，解析器就认了；输出前再全部去掉（[`Builder::event`]）。纯 ASCII 的不动，
/// `2*(3+4)*5` 不能变成斜体。
pub(super) fn relax_delimiters(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut relaxed = String::with_capacity(text.len());
    let mut start = 0;
    while start < chars.len() {
        let current = chars[start];
        if current != '*' && current != '~' {
            relaxed.push(current);
            start += 1;
            continue;
        }
        let length = chars[start..].iter().take_while(|&&c| c == current).count();
        let end = start + length;
        let before = start.checked_sub(1).map(|index| chars[index]);
        let after = chars.get(end).copied();
        if needs_relaxing(before, after) {
            relaxed.push(ZERO_WIDTH_SPACE);
        }
        relaxed.extend(&chars[start..end]);
        if needs_relaxing(after, before) {
            relaxed.push(ZERO_WIDTH_SPACE);
        }
        start = end;
    }
    relaxed
}

/// 定界符的 `inner` 一侧是标点、`outer` 一侧是文字，而且至少有一边不是 ASCII。
fn needs_relaxing(inner: Option<char>, outer: Option<char>) -> bool {
    let (Some(inner), Some(outer)) = (inner, outer) else {
        return false;
    };
    is_punctuation(inner)
        && !is_punctuation(outer)
        && !outer.is_whitespace()
        && !(inner.is_ascii() && outer.is_ascii())
}

/// 标准库没有 Unicode 标点的判断，这里只列中文里会用到的。漏掉的字符只是退回 CommonMark 原本的行为。
fn is_punctuation(c: char) -> bool {
    c.is_ascii_punctuation()
        || matches!(
            c,
            '\u{2010}'..='\u{2027}'
                | '\u{2030}'..='\u{205E}'
                | '\u{3001}'..='\u{303F}'
                | '\u{FF01}'..='\u{FF0F}'
                | '\u{FF1A}'..='\u{FF20}'
                | '\u{FF3B}'..='\u{FF40}'
                | '\u{FF5B}'..='\u{FF65}'
        )
}

pub(super) fn without_zero_width(text: &str) -> String {
    text.replace(ZERO_WIDTH_SPACE, "")
}
