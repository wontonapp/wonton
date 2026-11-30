use serde_json::Value;

/// 宿主页自己的策略：它要 fetch 核心的同源接口，并放进界面的 iframe。
pub(crate) fn host_policy() -> String {
    "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
     img-src data:; connect-src 'self'; frame-src 'self' about: data:; form-action 'self';"
        .to_owned()
}

/// 界面的策略：不给 `'self'`，界面是 opaque origin，不能拿主人会话直接打核心接口；
/// 只按资源声明的域名放开，所有工具和资源都经宿主页。
pub(crate) fn frame_policy(csp: Option<&Value>) -> String {
    let domains = |key: &str| {
        csp.and_then(|csp| csp.get(key))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|value| url::Url::parse(value).ok())
            .map(|url| url.origin().ascii_serialization())
            .collect::<Vec<_>>()
    };
    let resources = domains("resourceDomains");
    let connect = domains("connectDomains");
    let frames = domains("frameDomains");
    let base = domains("baseUriDomains");
    let list = |items: &[String]| {
        if items.is_empty() {
            String::new()
        } else {
            format!(" {}", items.join(" "))
        }
    };
    format!(
        "default-src 'none'; script-src 'unsafe-inline'{}; style-src 'unsafe-inline'{}; \
         img-src data:{}; font-src{}; connect-src{}; frame-src 'self' about: data:{}; \
         base-uri{}; form-action 'self';",
        list(&resources),
        list(&resources),
        list(&resources),
        list(&resources),
        list(&connect),
        list(&frames),
        list(&base),
    )
}
