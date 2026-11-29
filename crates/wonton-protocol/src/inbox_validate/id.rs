use super::error::{InboxInvalid, Invalid};

/// 动作或选项 id：`[a-z0-9_-]{1,32}`。
pub fn validate_action_id(field: &str, id: &str) -> Result<(), InboxInvalid> {
    if id.is_empty() || id.len() > 32 {
        return Err(Invalid::field(field, "要 1–32 个字符"));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(Invalid::field(field, "只能用小写字母、数字、_ 和 -"));
    }
    Ok(())
}

pub(super) fn validate_id(_field: &str, id: &str) -> Result<(), InboxInvalid> {
    split_id(id)?;
    Ok(())
}

/// 拆成（前缀字符，随机串）。前缀是任意小写字母，未知前缀不拒。
fn split_id(id: &str) -> Result<(char, &str), InboxInvalid> {
    let mut chars = id.chars();
    let Some(prefix) = chars.next() else {
        return Err(Invalid::field("id", "要“类型前缀-随机串”"));
    };
    if !prefix.is_ascii_lowercase() || chars.next() != Some('-') {
        return Err(Invalid::field("id", "要“类型前缀-随机串”"));
    }
    let rest = &id[prefix.len_utf8() + 1..];
    if rest.is_empty()
        || !rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(Invalid::field("id", "随机串只能用字母、数字、_ 和 -"));
    }
    Ok((prefix, rest))
}
