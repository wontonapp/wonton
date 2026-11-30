//! 建本地代理的 HTTP 客户端。

use super::*;

/// 建本地代理的 HTTP 客户端。
pub(crate) fn proxied_client(
    proxy: &wonton_protocol::ProxySettings,
) -> Result<Client, PluginProblem> {
    Client::builder()
        // 不复用连接：本地代理到回环地址，建连几乎没有代价；空闲的连接可能刚好被对面关掉，POST 不能自动重试，
        // 安装就会因此按“连接断了”处理。
        .pool_max_idle_per_host(0)
        .proxy(
            reqwest::Proxy::all(proxy_url(proxy)).map_err(|e| PluginProblem {
                reason: PluginFailure::Protocol,
                min_version: None,
                message: l10n!(
                    CATALOG,
                    language(),
                    "plugins-api-invalid-proxy",
                    reason = e.to_string()
                ),
                settings: None,
            })?,
        )
        .build()
        .map_err(|e| PluginProblem {
            reason: PluginFailure::Protocol,
            min_version: None,
            message: l10n!(
                CATALOG,
                language(),
                "plugins-api-http-client",
                reason = e.to_string()
            ),
            settings: None,
        })
}
