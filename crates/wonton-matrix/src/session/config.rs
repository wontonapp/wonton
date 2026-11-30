//! 登录参数和本地存储。

use std::path::PathBuf;

/// 登录参数。`Debug` 不输出代理的会话凭据和存储口令。
#[derive(Clone)]
pub struct SessionConfig {
    /// Tuwunel 的地址；经隧道时是客户端核心本地代理的地址。
    pub homeserver_url: String,
    /// 设备在服务器上的显示名。
    pub device_name: String,
    /// 本地存储。
    pub store: StoreConfig,
    /// HTTP 代理，如 `http://用户名:密码@127.0.0.1:端口`。经隧道访问时是客户端核心本地代理的地址和本次
    /// 启动的会话凭据；直连服务器时为空。
    pub proxy: Option<String>,
}

/// 本地存储。
#[derive(Clone)]
pub enum StoreConfig {
    /// 只放在内存里，进程退出即丢失，用于测试和一次性工具。
    InMemory,
    /// SQLite 持久化会话状态、加密密钥和事件、媒体缓存。
    Sqlite {
        /// 存储目录，每个账号一个。
        path: PathBuf,
        /// 加密本地存储的口令；`None` 表示不加密。
        passphrase: Option<String>,
    },
}

impl std::fmt::Debug for SessionConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionConfig")
            .field("homeserver_url", &self.homeserver_url)
            .field("device_name", &self.device_name)
            .field("store", &self.store)
            .field("proxy", &self.proxy.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

impl std::fmt::Debug for StoreConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InMemory => f.write_str("InMemory"),
            Self::Sqlite { path, passphrase } => f
                .debug_struct("Sqlite")
                .field("path", path)
                .field("passphrase", &passphrase.as_ref().map(|_| "<redacted>"))
                .finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 代理地址里带着本地代理的会话凭据，存储口令能解开本地的密钥：都不能随 `Debug` 进日志。
    #[test]
    fn debug_hides_proxy_credentials_and_the_store_passphrase() {
        let config = SessionConfig {
            homeserver_url: "http://matrix.wonton.localhost".to_owned(),
            device_name: "手机".to_owned(),
            store: StoreConfig::Sqlite {
                path: PathBuf::from("/data/matrix/store"),
                passphrase: Some("store-passphrase".to_owned()),
            },
            proxy: Some("http://wonton:proxy-password@127.0.0.1:49152".to_owned()),
        };
        let printed = format!("{config:?}");
        assert!(!printed.contains("proxy-password"), "{printed}");
        assert!(!printed.contains("store-passphrase"), "{printed}");
        assert!(printed.contains("matrix.wonton.localhost"), "{printed}");
    }
}
