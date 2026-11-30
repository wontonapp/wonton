//! 构造访问 GitHub 的客户端：生产走主人的代理，测试连到替身。

use std::time::Duration;

use super::super::egress::core_proxy::CoreProxy;
use super::GitHub;

/// 一次请求最多等这么久：GitHub 在国内时常很慢，但不能让预览一直挂着。
const TIMEOUT: Duration = Duration::from_secs(30);
// hyper-util 按地址分摊连接时限；不设时，首个不通的 IPv4 会耗尽整个请求期限，后续地址没有机会。
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

impl GitHub {
    pub fn new(proxy: &CoreProxy) -> Self {
        let client = client(proxy).build().expect("GitHub 客户端的配置是固定的");
        Self {
            client,
            git: "https://github.com".to_owned(),
            raw: "https://raw.githubusercontent.com".to_owned(),
            api: "https://api.github.com".to_owned(),
        }
    }

    /// 连到测试替身：两个地址都是它，不走代理。
    #[cfg(test)]
    pub fn for_test(base: &str) -> Self {
        let client = client(&CoreProxy::default())
            .timeout(Duration::from_secs(5))
            .no_proxy()
            .build()
            .unwrap();
        Self {
            client,
            git: base.to_owned(),
            raw: base.to_owned(),
            api: base.to_owned(),
        }
    }
}

pub(super) fn client(proxy: &CoreProxy) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .proxy(proxy.for_client())
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(TIMEOUT)
        .user_agent(format!("wonton-core/{}", crate::build_info::version()))
}
