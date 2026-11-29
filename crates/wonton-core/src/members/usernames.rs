use crate::owner;

/// 邀请时按显示名生成用户名：显示名是 ASCII 的才生成——转小写、去掉不合 ADR-0022 规则的字符；
/// 不是 ASCII、或者清理后不合规则（空了、开头不是字母），返回没有，调用方用 `family<n>`。
pub fn username_candidate(display_name: &str) -> Option<String> {
    if !display_name.is_ascii() {
        return None;
    }
    let cleaned: String = display_name
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '-')
        .collect();
    owner::check_username(&cleaned).ok().map(|_| cleaned)
}

/// `family<n>`，n 从 1 起取最小的空号。
pub fn family_username(taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|n| format!("family{n}"))
        .find(|candidate| !taken(candidate))
        .expect("家人数量不设上限，空号总能找到")
}
