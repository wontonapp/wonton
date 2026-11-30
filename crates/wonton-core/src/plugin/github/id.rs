//! 提交号的形状。

/// 40 位小写十六进制：git 的 SHA-1 对象名。
pub fn is_commit_id(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
