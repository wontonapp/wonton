use serde_json::Value;

use super::OidcError;

/// 发现文档的路径。经网关的两个主机名（`auth.<base>`、[`crate::config::PLUGIN_AUTH_HOST`]）都走它。
pub const DISCOVERY_PATH: &str = "/.well-known/openid-configuration";

/// 浏览器访问的端点。
const BROWSER_ENDPOINTS: [&str; 2] = ["authorization_endpoint", "end_session_endpoint"];

/// 插件后端访问的端点。
const BACKEND_ENDPOINTS: [&str; 4] = [
    "token_endpoint",
    "userinfo_endpoint",
    "jwks_uri",
    "revocation_endpoint",
];

/// 按谁访问改写发现文档里的端点（ADR-0063）：浏览器走的换成 `browser_origin`，插件后端走的换成 `backend_origin`。
/// 只换 scheme、主机和端口，路径和查询原样；其余字段不动。没写的端点跳过，写不成地址的报协议错。
pub fn rewrite_discovery(
    document: &mut Value,
    browser_origin: &str,
    backend_origin: &str,
) -> Result<(), OidcError> {
    let origin = |text: &str| -> Result<url::Url, OidcError> {
        text.parse()
            .map_err(|e| OidcError::Protocol(format!("起点 {text} 不是地址（{e}）")))
    };
    let browser = origin(browser_origin)?;
    let backend = origin(backend_origin)?;
    for (keys, origin) in [
        (&BROWSER_ENDPOINTS[..], &browser),
        (&BACKEND_ENDPOINTS[..], &backend),
    ] {
        for key in keys {
            let Some(field) = document.get_mut(key) else {
                continue;
            };
            let Some(text) = field.as_str() else {
                return Err(OidcError::Protocol(format!("端点 {key} 不是字符串")));
            };
            let mut url: url::Url = text
                .parse()
                .map_err(|e| OidcError::Protocol(format!("端点 {key} 不是地址（{e}）")))?;
            if url.set_scheme(origin.scheme()).is_err() {
                return Err(OidcError::Protocol(format!("端点 {key} 换不了协议")));
            }
            url.set_host(origin.host_str())
                .map_err(|e| OidcError::Protocol(format!("端点 {key} 换不了主机名（{e}）")))?;
            url.set_port(origin.port())
                .map_err(|_| OidcError::Protocol(format!("端点 {key} 换不了端口")))?;
            *field = Value::String(url.into());
        }
    }
    Ok(())
}
