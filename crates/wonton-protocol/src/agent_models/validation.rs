use super::limits::MAX_MODELS_TEXT_CHARS;

/// 插件给的网址能不能在 App 里打开：只收 `https://`，不收别的 scheme，防止插件让 App 打开任意协议。
pub fn is_browser_url(url: &str) -> bool {
    // 网址的 scheme 不分大小写（RFC 3986 第 3.1 节）：`HTTPS://` 也是 https。
    url.split_once("://").is_some_and(|(scheme, rest)| {
        scheme.eq_ignore_ascii_case("https")
            && !rest.is_empty()
            && !rest.starts_with('/')
            && !url.chars().any(|c| c.is_whitespace() || c.is_control())
    })
}

/// 插件输出哪里不合格。核心据此把这次调用算上游出错。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelsOutputProblem(pub String);

pub(super) fn text(field: &str, value: &str, max: usize) -> Result<(), ModelsOutputProblem> {
    if value.trim().is_empty() || value.chars().count() > max || value.chars().any(char::is_control)
    {
        return Err(ModelsOutputProblem(format!(
            "{field} is empty, too long or has control characters"
        )));
    }
    Ok(())
}

pub(super) fn optional_text(field: &str, value: Option<&str>) -> Result<(), ModelsOutputProblem> {
    value.map_or(Ok(()), |value| text(field, value, MAX_MODELS_TEXT_CHARS))
}
